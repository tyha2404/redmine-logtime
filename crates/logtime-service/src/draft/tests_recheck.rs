//! Hours logged after the analysis.

use logtime_core::RecurringTask;
use redmine_client::TimeEntry;

use super::plan::answered;
use super::*;

fn logged(id: u32, day: u32, issue: u32, hours: f64, comment: &str) -> TimeEntry {
    serde_json::from_value(json!({
        "id": id, "project": {"id": 3, "name": "ABC"}, "issue": {"id": issue},
        "user": {"id": 5, "name": "Dev A"}, "activity": {"id": 9, "name": "Development"},
        "hours": hours, "comments": comment, "spent_on": d(day),
    }))
    .unwrap()
}

fn settings() -> Settings {
    let daily = RecurringTask {
        id: "daily".into(),
        issue_id: 9,
        label: "#9 Họp daily".into(),
        hours: 0.5,
        ..RecurringTask::default()
    };
    Settings {
        recurring: vec![daily],
        ..Given::new().settings
    }
}

/// The 2h of the 27th the analysis already knew of.
fn known() -> TimeEntry {
    logged(1, 27, 70, 2.0, "Việc khác")
}

#[test]
fn hours_logged_since_are_counted() {
    let settings = settings();
    let today = d(27);
    let mut draft = draft();
    assert!(!draft.recheck(&[known()], &settings, today), "nothing new");
    assert_eq!(hours(&draft.rows("a")), [7.5, 3.0]);

    // 3h by hand on the 26th, and task "a" itself on the 27th.
    let by_hand = logged(2, 26, 71, 3.0, "Hỗ trợ");
    let same = logged(3, 27, 72, 1.0, "Việc a");
    let entries = [known(), by_hand, same];
    draft.set_parent("b", parent(2));
    assert!(draft.recheck(&entries, &settings, today));
    assert_eq!(hours(&draft.rows("a")), [4.5], "the 27th is logged already");
    assert_eq!(hours(&draft.rows("b")), [4.5]);
    let day = draft.day(d(26), &settings);
    assert_eq!((day.existing, day.planned), (3.0, 5.0));
    let dropped = &draft.task("a").unwrap().duplicates;
    assert_eq!(dropped.len(), 1);
    assert_eq!(dropped[0].date, d(27));
    assert!(!draft.recheck(&entries, &settings, today), "only once");
    assert_eq!(draft.task("a").unwrap().duplicates.len(), 1);

    // What the user chose stays.
    assert_eq!(draft.choice("b").unwrap().parent.as_ref().unwrap().id, 2);

    // The day is full now, and the stand-up is on Redmine too.
    let full = [
        known(),
        logged(4, 26, 9, 0.5, ""),
        logged(5, 26, 71, 7.5, ""),
    ];
    let mut draft = super::draft();
    assert!(draft.recheck(&full, &settings, today));
    assert_eq!(hours(&draft.rows("a")), [0.0, 3.0]);
    let recurring: Vec<_> = draft.recurring_rows().iter().map(|r| r.row.date).collect();
    assert_eq!(recurring, [d(27)]);
}

#[test]
fn typed_hours_and_ticks_survive_a_recheck() {
    let settings = settings();
    let mut draft = draft();
    draft.set_hours("a|2026-10-26", 6.0);
    draft.set_on(
        &["b|2026-10-27".into(), "rec|daily|2026-10-27".into()],
        false,
    );
    let more = logged(2, 26, 71, 3.0, "Hỗ trợ");
    draft.recheck(&[known(), more], &settings, d(27));
    assert_eq!(hours(&draft.rows("a")), [6.0, 6.0]);
    assert!(!draft.rows("b")[0].on);
    let day = draft.day(d(26), &settings);
    assert_eq!(
        day.state,
        DayState::Over,
        "said, not changed behind their back"
    );

    // Recurring work that was not due before follows the rule of a new analysis.
    let mut view = view();
    view.recurring.clear();
    view.missing = vec![d(27)];
    view.analysis.tasks.retain(|t| t.key == "none");
    view.tasks.clear();
    draft.adopt(Some(view));
    draft.recheck(&[], &settings, d(27));
    assert!(draft.recurring_rows().iter().any(|r| r.row.date == d(27)));
    let missing = draft.view().unwrap().missing.clone();
    for r in draft.recurring_rows() {
        assert_eq!(r.row.on, !missing.contains(&r.row.date), "{r:?}");
    }
}

#[test]
fn what_this_report_wrote_is_not_counted_twice() {
    let given = Given {
        settings: settings(),
        ..Given::new()
    };
    let mut draft = draft();
    draft.set_parent("b", parent(2));
    let plan = draft.write_plan(&given.context(), &[]).unwrap();
    let mut batch = answered(&plan, &["b|2026-10-27"]);
    let mut entries = vec![known()];
    for (n, op) in batch.ops.iter_mut().enumerate() {
        let OpPayload::CreateTimeEntry(item) = &op.payload else {
            continue;
        };
        if op.status == OpStatus::Done {
            let id = 900 + n as u32;
            op.result_id = Some(id);
            let day = chrono::Datelike::day(&item.date);
            entries.push(logged(id, day, 80, item.hours, &item.comments));
        }
    }
    draft.after_write(&batch);
    let totals = |draft: &Draft| -> Vec<_> {
        let days = draft.days(&given.settings).into_iter();
        days.map(|d| (d.existing, d.planned)).collect()
    };
    let before = totals(&draft);
    assert!(!draft.recheck(&entries, &given.settings, d(27)));
    assert_eq!(totals(&draft), before);
    assert_eq!(hours(&draft.rows("a")), [7.5, 3.0]);

    // Even when the same work is on Redmine once more, or the day has no room left.
    entries.push(logged(2, 26, 71, 8.0, "Việc a"));
    draft.recheck(&entries, &given.settings, d(27));
    let day = draft.day(d(26), &given.settings);
    assert_eq!((day.existing, day.planned), (8.0, 8.0));
}

#[test]
fn nothing_to_write_is_zero_hours() {
    // An empty sum of floats is -0.
    let empty = Draft::default();
    assert_eq!(hours_text(empty.total_hours()), "0h");
    assert_eq!(hours_text(-0.0), "0h");
}
