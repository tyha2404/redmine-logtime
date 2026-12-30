use chrono::NaiveDate;
use logtime_core::{LeaveType, Settings};
use logtime_engine::model::{Batch, ItemKind, Op, OpPayload, OpStatus, Target, WritePlan};
use serde_json::{Value, json};

use super::*;
use crate::IssueBrief;

#[path = "tests_plan.rs"]
mod plan;
#[path = "tests_recheck.rs"]
mod recheck;

fn d(day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 10, day).unwrap()
}

fn issue(id: u32, subject: &str) -> Value {
    json!({"id": id, "subject": subject, "project_id": 3, "project_name": "ABC", "tracker": "Feature",
           "status": "New", "parent_id": null})
}

fn task(key: &str, parent: Option<u32>, days: &[u32]) -> Value {
    let days: Vec<Value> = days
        .iter()
        .map(|x| json!({"date": d(*x), "weight": 1.0}))
        .collect();
    json!({"key": key, "text": format!("Việc {key}"), "parent_issue_id": parent,
           "existing_subtask_id": null, "days": days})
}

fn capacity(day: u32, existing: f64, leave: f64) -> Value {
    json!({"date": d(day), "workday": true, "existing_hours": existing, "leave_hours": leave,
           "capacity": 8.0 - existing - leave})
}

/// Task "a" (parent #1) on the 26th and 27th, task "b" (no parent) on the 27th; a daily stand-up.
fn view() -> ReportView {
    let tasks = [task("a", Some(1), &[26, 27]), task("b", None, &[27])];
    let recurring = |day: u32| {
        json!({"id": "daily", "date": d(day), "issue_id": 9, "label": "#9 Họp daily", "hours": 0.5,
               "activity_id": null, "comments": ""})
    };
    serde_json::from_value(json!({
        "analysis": {"period_from": d(26), "period_to": d(27), "tasks": tasks},
        "tasks": [
            {"task": tasks[0], "parent": issue(1, "Công nợ"), "existing_subtask": null, "problems": []},
            {"task": tasks[1], "parent": null, "existing_subtask": null,
             "problems": ["Chưa tìm được task cha, hãy nhập số issue."]},
        ],
        "days": [capacity(26, 0.0, 0.0), capacity(27, 2.0, 0.0)],
        "skipped_future": [],
        "recurring": [recurring(26), recurring(27)],
    }))
    .unwrap()
}

fn draft() -> Draft {
    let mut draft = Draft::default();
    draft.adopt(Some(view()));
    draft
}

fn parent(id: u32) -> IssueBrief {
    serde_json::from_value(issue(id, "Sự kiện")).unwrap()
}

fn hours(rows: &[Row]) -> Vec<f64> {
    rows.iter().map(|r| r.hours).collect()
}

struct Given {
    settings: Settings,
    values: FieldValues,
}

impl Given {
    fn new() -> Self {
        Self {
            settings: Settings {
                leave_types: vec![LeaveType {
                    key: "annual".into(),
                    label: "Nghỉ phép năm".into(),
                    project_id: 108,
                    verb: "xin nghỉ phép".into(),
                    ..LeaveType::default()
                }],
                leave_name: "BE - Tên".into(),
                default_activity_id: Some(9),
                ..Settings::default()
            },
            values: FieldValues::new(),
        }
    }

    fn context(&self) -> Context<'_> {
        Context {
            settings: &self.settings,
            tracker_id: Some(5),
            values: &self.values,
        }
    }
}

#[test]
fn choices_apply_to_every_day() {
    let mut draft = draft();
    // 8h − 0.5h stand-up, and 6h free − 0.5h stand-up shared by two tasks.
    assert_eq!(hours(&draft.rows("a")), [7.5, 3.0]);
    assert_eq!(hours(&draft.rows("b")), [2.5]);

    draft.set_parent("b", parent(2));
    assert_eq!(draft.choice("b").unwrap().parent.as_ref().unwrap().id, 2);
    assert!(
        draft.task("b").unwrap().problems.is_empty(),
        "the parent is found now"
    );

    let key = draft.choice("a").unwrap().sub_key.clone();
    draft.set_parent("a", parent(2));
    let plan = draft.write_plan(&Given::new().context(), &[]).unwrap();
    let of_a: Vec<_> = plan
        .subtasks
        .iter()
        .filter(|s| s.subject == "Việc a")
        .collect();
    assert_eq!(of_a.len(), 1, "one new sub-task for both days");
    assert_eq!(of_a[0].parent_id, 2);
    assert_ne!(of_a[0].key, key, "another parent is another sub-task");

    // A stand-up on a day nothing was reported for starts unticked.
    let mut view = view();
    view.missing = vec![d(27)];
    draft.adopt(Some(view));
    let ticked: Vec<bool> = draft.recurring_rows().iter().map(|r| r.row.on).collect();
    assert_eq!(ticked, [true, false]);
}

#[test]
fn a_day_never_passes_24_hours() {
    let given = Given::new();
    let mut draft = draft();
    assert_eq!(
        draft.blocker(&given.context()).as_deref(),
        Some("1 việc chưa có task cha.")
    );
    draft.set_parent("b", parent(2));
    assert_eq!(draft.blocker(&given.context()), None);

    draft.set_subject("b", "  ");
    assert_eq!(
        draft.blocker(&given.context()).as_deref(),
        Some("Nhập tên cho task con mới.")
    );
    draft.set_subject("b", "Việc b");

    let no_tracker = Context {
        tracker_id: None,
        ..given.context()
    };
    assert_eq!(
        draft.blocker(&no_tracker).as_deref(),
        Some("Chưa chọn tracker cho task con trong Cài đặt.")
    );

    let mut blank = Given::new();
    blank.values.insert(
        "a".into(),
        vec![CustomField {
            id: 4,
            name: "Epic type".into(),
            value: json!(""),
        }],
    );
    assert_eq!(
        draft.blocker(&blank.context()).as_deref(),
        Some("Chọn Epic type cho task con mới.")
    );

    let id = draft.rows("a")[1].id.clone();
    draft.set_hours(&id, 25.0);
    assert_eq!(
        draft.blocker(&given.context()).as_deref(),
        Some("Số giờ mỗi ngày phải từ 0 đến 24.")
    );
    draft.set_hours(&id, 22.0);
    assert_eq!(
        draft.blocker(&given.context()).as_deref(),
        Some("Ngày 27/10 vượt 24h, hãy giảm số giờ.")
    );
    draft.set_on(&draft.all_ids(), false);
    assert_eq!(
        draft.blocker(&given.context()).as_deref(),
        Some("Không có giờ nào để ghi.")
    );
}

#[test]
fn unknown_work_stays_free() {
    let settings = Given::new().settings;
    let mut view = view();
    view.recurring.clear();
    let line = |text: &str| json!({"date": d(27), "text": text});
    let unmatched: Vec<Value> = (1..=6).map(|n| line(&format!("Việc lạ {n}"))).collect();
    view.analysis.unmatched = serde_json::from_value(json!(unmatched)).unwrap();
    view.analysis.unwritten_leave = serde_json::from_value(json!([line("nghỉ sáng")])).unwrap();
    view.days[1].reserved = 4.0;
    let mut draft = Draft::default();
    draft.adopt(Some(view));

    // 6h free on the 27th, 4h of them kept for what was not recognised.
    assert_eq!(hours(&draft.rows("b")), [1.0]);
    assert_eq!(
        draft.day(d(27), &settings).warnings,
        [
            "Còn thiếu 4h để đủ 8h.",
            "Còn 6 việc chưa nhận ra: “Việc lạ 1”, “Việc lạ 2”, “Việc lạ 3”, “Việc lạ 4”, “Việc lạ 5” và 1 dòng khác.",
            "Báo cáo có nghỉ phép, chưa ghi. Dùng Xin nghỉ trên Lịch tháng.",
        ]
    );
    assert_eq!(draft.day(d(26), &settings).warnings, Vec::<String>::new());

    // Unticking the other task does not hand it the kept hours.
    let a = draft.rows("a")[1].id.clone();
    draft.set_on(&[a], false);
    assert_eq!(hours(&draft.rows("b")), [2.0]);
}

#[test]
fn recurring_work_waits_on_a_day_that_only_tells_of_leave() {
    let on_27 = |with_task: bool| {
        let mut view = view();
        let line = json!([{"date": d(27), "text": "nghỉ sáng"}]);
        view.analysis.unwritten_leave = serde_json::from_value(line).unwrap();
        if !with_task {
            for task in &mut view.analysis.tasks {
                task.days.retain(|x| x.date != d(27));
            }
        }
        let mut draft = Draft::default();
        draft.adopt(Some(view));
        let rows = draft.recurring_rows();
        rows.iter().find(|r| r.row.date == d(27)).unwrap().row.on
    };
    assert!(on_27(true), "work was reported that day");
    assert!(!on_27(false), "only leave was");
}
