//! What a write does, in words: the dialog and the history say it the same way.

use chrono::NaiveDate;
use logtime_engine::model::{Op, OpPayload, OpStatus, Target, WritePlan};

use crate::draft::hours_text;

fn day(date: NaiveDate) -> String {
    date.format("%d/%m").to_string()
}

fn subtask_name(key: &str, ops: &[Op]) -> String {
    let created = ops.iter().find_map(|o| match &o.payload {
        OpPayload::CreateSubtask(s) if s.key == key => Some((o.result_id, &s.subject)),
        _ => None,
    });
    match created {
        Some((Some(id), subject)) => format!("#{id} {subject}"),
        Some((None, subject)) => subject.clone(),
        None => "task con mới".into(),
    }
}

/// "3 logtime, 26/10–28/10" or "Đổi tên #77": the batch name in the history.
pub fn batch_label(plan: &WritePlan) -> String {
    let dates = || plan.items.iter().map(|i| i.date);
    let count = plan.items.len();
    let mut parts = Vec::new();
    if let (Some(from), Some(to)) = (dates().min(), dates().max()) {
        let span = match from == to {
            true => day(from),
            false => format!("{}–{}", day(from), day(to)),
        };
        parts.push(format!("{count} logtime, {span}"));
    }
    if !plan.renames.is_empty() {
        let ids = plan.renames.iter().map(|r| format!("#{}", r.issue_id));
        parts.push(format!("Đổi tên {}", ids.collect::<Vec<_>>().join(", ")));
    }
    parts.join("; ")
}

/// One line for an op; `ops` names the sub-tasks created with it.
pub fn describe(op: &Op, ops: &[Op]) -> String {
    match &op.payload {
        OpPayload::CreateSubtask(s) => {
            let id = op.result_id.map(|id| format!(", thành #{id}"));
            let id = id.unwrap_or_default();
            format!("Tạo task con “{}” dưới #{}{id}", s.subject, s.parent_id)
        }
        OpPayload::RenameIssue(r) => {
            let (id, before, after) = (r.issue_id, &r.before, r.after.trim());
            format!("Đổi tên #{id}: “{before}” → “{after}”")
        }
        OpPayload::CreateTimeEntry(i) => {
            let target = match &i.target {
                Target::Issue { label, .. } => label.clone(),
                Target::NewSubtask { key } => subtask_name(key, ops),
            };
            format!("{}: {} vào {target}", day(i.date), hours_text(i.hours))
        }
    }
}

/// Ops a batch is about: new entries and renames, not the sub-tasks created for them.
pub fn is_main(op: &Op) -> bool {
    !matches!(op.payload, OpPayload::CreateSubtask(_))
}

/// ("ghi", "logtime"), ("đổi tên", "task"), or ("cập nhật", "mục") when mixed.
pub fn what(ops: &[Op]) -> (&'static str, &'static str) {
    let main = || ops.iter().filter(|o| is_main(o));
    let renames = main()
        .filter(|o| matches!(o.payload, OpPayload::RenameIssue(_)))
        .count();
    match renames {
        0 => ("ghi", "logtime"),
        n if n == main().count() => ("đổi tên", "task"),
        _ => ("cập nhật", "mục"),
    }
}

pub fn mark(status: OpStatus) -> &'static str {
    match status {
        OpStatus::Done => "✓",
        OpStatus::Failed => "✕",
        OpStatus::Undone => "↺",
        OpStatus::Replaced => "↷",
        OpStatus::Pending | OpStatus::Running => "…",
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn op(id: i64, payload: Value, result: Option<u32>) -> Op {
        Op {
            id,
            seq: id,
            payload: serde_json::from_value(payload).unwrap(),
            status: OpStatus::Done,
            result_id: result,
            error: None,
        }
    }

    #[test]
    fn a_batch_reads_the_same_everywhere() {
        let subtask = json!({"op": "create_subtask", "key": "k", "parent_id": 42, "parent_subject": "Công nợ",
            "project_id": 1, "project_name": "ABC", "tracker_id": 2, "subject": "Sửa feedback"});
        let item = |day: u32, target: Value| {
            json!({"op": "create_time_entry", "id": format!("i{day}"), "date": format!("2026-10-{day}"),
                "target": target, "hours": 7.5, "activity_id": 9, "comments": "", "kind": "work"})
        };
        let new = json!({"type": "new_subtask", "key": "k"});
        let known = json!({"type": "issue", "issue_id": 9, "label": "#9 Họp"});
        let rename =
            json!({"op": "rename_issue", "issue_id": 77, "before": "Cũ", "after": " Mới "});
        let mut ops = vec![
            op(1, subtask, None),
            op(2, item(26, new), None),
            op(3, item(28, known), None),
        ];
        assert_eq!(
            describe(&ops[0], &ops),
            "Tạo task con “Sửa feedback” dưới #42"
        );
        assert_eq!(describe(&ops[1], &ops), "26/10: 7.5h vào Sửa feedback");
        assert_eq!(describe(&ops[2], &ops), "28/10: 7.5h vào #9 Họp");
        ops[0].result_id = Some(500);
        assert_eq!(
            describe(&ops[0], &ops),
            "Tạo task con “Sửa feedback” dưới #42, thành #500"
        );
        assert_eq!(describe(&ops[1], &ops), "26/10: 7.5h vào #500 Sửa feedback");
        assert_eq!(what(&ops), ("ghi", "logtime"));

        let renamed = op(4, rename, None);
        assert_eq!(describe(&renamed, &[]), "Đổi tên #77: “Cũ” → “Mới”");
        assert_eq!(what(std::slice::from_ref(&renamed)), ("đổi tên", "task"));
        ops.push(renamed);
        assert_eq!(what(&ops), ("cập nhật", "mục"));

        let mut plan = WritePlan::default();
        for op in &ops {
            match &op.payload {
                OpPayload::CreateTimeEntry(i) => plan.items.push(i.clone()),
                OpPayload::RenameIssue(r) => plan.renames.push(r.clone()),
                OpPayload::CreateSubtask(_) => {}
            }
        }
        assert_eq!(batch_label(&plan), "2 logtime, 26/10–28/10; Đổi tên #77");
        plan.renames.clear();
        plan.items.truncate(1);
        assert_eq!(batch_label(&plan), "1 logtime, 26/10");
    }
}
