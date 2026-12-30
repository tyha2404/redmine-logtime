//! What a write sends, and what is kept after it.

use super::*;
use crate::LeaveParent;

fn leave_parent() -> LeaveParent {
    LeaveParent {
        id: 70,
        subject: "Xin nghỉ phép Tháng 10.2026".into(),
        project_id: 108,
        project_name: "Annual Leave".into(),
        tracker_id: 3,
    }
}

fn with_leave() -> Draft {
    let mut view = view();
    view.analysis.leave =
        vec![serde_json::from_value(json!({"date": d(27), "hours": 4.0})).unwrap()];
    // As `build_view` does, the leave comes off the free hours of its day.
    view.days[1] = serde_json::from_value(capacity(27, 2.0, 4.0)).unwrap();
    let mut draft = Draft::default();
    draft.adopt(Some(view));
    draft.set_parent("b", parent(2));
    draft
}

/// The batch Redmine answers with: every op of the plan, those on `refused` items failed.
pub(super) fn answered(plan: &WritePlan, refused: &[&str]) -> Batch {
    let ops = logtime_engine::plan::build_ops(plan).unwrap();
    let ops = ops
        .into_iter()
        .enumerate()
        .map(|(n, payload)| {
            let failed = matches!(&payload, OpPayload::CreateTimeEntry(i) if refused.contains(&i.id.as_str()));
            Op {
                id: n as i64 + 100,
                seq: n as i64,
                status: if failed { OpStatus::Failed } else { OpStatus::Done },
                result_id: (!failed).then_some(n as u32 + 500),
                error: failed.then(|| "Redmine từ chối".to_string()),
                payload,
            }
        })
        .collect();
    Batch {
        id: 1,
        created_at: String::new(),
        label: "test".into(),
        redmine_url: String::new(),
        ops,
    }
}

#[test]
fn the_plan_lists_everything_to_create() {
    let given = Given::new();
    let draft = with_leave();
    assert_eq!(draft.leave_needed(&given.settings), [(108, d(27))]);

    let missing = draft.write_plan(&given.context(), &[]).unwrap_err();
    assert!(
        missing.message.contains("task cha nghỉ phép"),
        "{missing:?}"
    );

    let plan = draft
        .write_plan(&given.context(), &[leave_parent()])
        .unwrap();
    let subjects: Vec<&str> = plan.subtasks.iter().map(|s| s.subject.as_str()).collect();
    assert_eq!(
        subjects,
        [
            "Việc a",
            "Việc b",
            "BE - Tên xin nghỉ phép 1/2 ngày 27/10/2026"
        ]
    );
    assert_eq!(plan.subtasks[2].parent_id, 70);
    assert_eq!(plan.subtasks[2].start_date, Some(d(27)));
    assert_eq!(plan.items.len(), 6, "3 work, 2 stand-ups, 1 leave");
    let leave = plan
        .items
        .iter()
        .find(|i| i.kind == ItemKind::Leave)
        .unwrap();
    assert_eq!(
        (leave.hours, leave.comments.as_str()),
        (4.0, "Nghỉ phép năm nửa ngày")
    );
    let standup = plan
        .items
        .iter()
        .find(|i| i.id == "rec|daily|2026-10-26")
        .unwrap();
    assert_eq!(standup.comments, "Họp daily");
    assert_eq!(standup.activity_id, Some(9));
    assert!(matches!(standup.target, Target::Issue { issue_id: 9, .. }));
    assert!(plan.replaces.is_empty());
    assert_eq!(
        draft.summary_line(),
        "Báo cáo từ 26/10 đến 27/10: 6 logtime, 14h sẽ được ghi, 1 ngày nghỉ phép."
    );
}

#[test]
fn rewriting_replaces_the_refused_entry() {
    let given = Given::new();
    let mut draft = draft();
    draft.set_parent("b", parent(2));
    let plan = draft.write_plan(&given.context(), &[]).unwrap();
    let batch = answered(&plan, &["b|2026-10-27"]);

    let written = draft.after_write(&batch);
    assert_eq!(
        (written.done, written.failed, written.finished),
        (4, 1, false)
    );
    let learned: Vec<_> = written
        .learned
        .iter()
        .map(|l| (l.text.as_str(), l.parent_id))
        .collect();
    assert_eq!(learned, [("Việc a", 1)], "only what reached Redmine");
    assert!(draft.rows("a").iter().all(|r| r.written));

    let again = draft.write_plan(&given.context(), &[]).unwrap();
    assert_eq!(again.items.len(), 1, "what is written stays written");
    let failed = batch
        .ops
        .iter()
        .find(|o| o.status == OpStatus::Failed)
        .unwrap();
    assert_eq!(again.replaces, [failed.id]);

    // Once all of it is on Redmine the result closes; the typed text stays.
    draft.text = "báo cáo".into();
    let last = draft.after_write(&answered(&again, &[]));
    assert!(last.finished);
    assert!(draft.view().is_none());
    assert_eq!(draft.text, "báo cáo");
}

#[test]
fn dropping_parentless_work_keeps_the_other_hours() {
    let mut draft = draft();
    assert_eq!(draft.parentless_count(), 1);
    assert_eq!(draft.all_ids().len(), 5);
    draft.drop_parentless();
    assert_eq!(draft.parentless_count(), 0);
    assert_eq!(
        hours(&draft.rows("a")),
        [7.5, 3.0],
        "not spread over the freed hours"
    );
    assert!(!draft.rows("b")[0].on);

    draft.set_on(&draft.all_ids(), false);
    assert_eq!(draft.count(), 0);
    draft.set_on(&draft.all_ids(), true);
    assert_eq!(draft.count(), 5);
}

#[test]
fn a_day_adds_up_its_hours() {
    assert_eq!(parse_hours("1,3"), Some(1.25));
    assert_eq!(parse_hours(" 2.5 "), Some(2.5));
    assert_eq!(parse_hours("-1"), None);
    assert_eq!(parse_hours("hai"), None);

    let settings = Given::new().settings;
    let mut draft = draft();
    let day = draft.day(d(27), &settings);
    // 2h on Redmine, 3h of "a", 2.5h of "b", 0.5h stand-up.
    assert_eq!(
        (day.existing, day.planned, day.state),
        (2.0, 6.0, DayState::Full)
    );
    assert!(day.warnings.is_empty());

    let id = draft.rows("a")[1].id.clone();
    draft.set_hours(&id, 4.0);
    assert_eq!(draft.day(d(27), &settings).state, DayState::Over);
    assert_eq!(draft.day(d(27), &settings).warnings, ["Vượt 1h so với 8h."]);
    draft.set_hours(&id, 1.0);
    assert_eq!(
        draft.day(d(27), &settings).warnings,
        ["Còn thiếu 2h để đủ 8h."]
    );

    // A day off that gets hours, and a day nothing was reported for.
    let mut view = view();
    view.days[0].workday = false;
    view.missing = vec![d(27)];
    let mut draft = Draft::default();
    draft.adopt(Some(view));
    let warnings = |day| draft.day(d(day), &settings).warnings;
    assert_eq!(warnings(26), ["Ngày nghỉ hoặc ngày lễ."]);
    assert_eq!(warnings(27)[0], "Không có báo cáo, có thể là ngày nghỉ.");
}

#[test]
fn an_unticked_day_off_is_not_sent() {
    let given = Given::new();
    let mut draft = with_leave();
    draft.set_on(&[leave_id(d(27))], false);
    assert_eq!(draft.leave_needed(&given.settings), []);
    let plan = draft.write_plan(&given.context(), &[]).unwrap();
    assert!(plan.items.iter().all(|i| i.kind == ItemKind::Work));
}
