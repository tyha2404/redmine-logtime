//! Logging by hand: one time entry on an issue, or on a new sub-task of it.

use chrono::NaiveDate;
use logtime_core::Settings;
use logtime_core::recurring::FixedEntry;
use logtime_engine::model::{ItemKind, PlanItem, SubtaskDraft, Target, WritePlan};

use super::choices::new_key;
use super::hours_text;
use super::plan::recurring_item;
use crate::IssueBrief;

/// The form as typed.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Entry {
    /// Log on a new sub-task of `issue` instead of on `issue`.
    pub new_subtask: bool,
    pub issue: Option<IssueBrief>,
    pub subject: String,
    pub tracker: Option<u32>,
    pub hours: String,
    pub activity: Option<u32>,
    pub comments: String,
    /// Ops of this form that Redmine refused: writing it again replaces them.
    pub refused: Vec<i64>,
}

impl Entry {
    /// The form of a day with `free` hours left.
    pub fn new(settings: &Settings, free: f64) -> Self {
        let hours = if free > 0.0 { free } else { 1.0 };
        Self {
            tracker: settings.subtask_tracker_id,
            hours: hours_text(hours).trim_end_matches('h').to_string(),
            activity: settings.default_activity_id,
            ..Self::default()
        }
    }

    /// The plan to confirm, or what is wrong with the form.
    pub fn write_plan(&self, date: NaiveDate) -> Result<WritePlan, String> {
        let Some(issue) = &self.issue else {
            return Err(if self.new_subtask {
                "Chọn issue cha của task con.".into()
            } else {
                "Chọn issue để ghi vào.".into()
            });
        };
        let typed = self.hours.trim().replace(',', ".");
        let hours = typed.parse::<f64>().ok().filter(|h| h.is_finite());
        let hours = hours.ok_or("Nhập số giờ, ví dụ 2 hoặc 1.5.")?;
        if !(hours > 0.0 && hours <= 24.0) {
            return Err("Số giờ phải lớn hơn 0 và không quá 24.".into());
        }
        let activity = self.activity.ok_or("Chọn hoạt động.")?;
        let mut plan = WritePlan {
            replaces: self.refused.clone(),
            ..WritePlan::default()
        };
        let mut comments = self.comments.trim().to_string();
        let target = if self.new_subtask {
            let subject = self.subject.trim();
            if subject.is_empty() {
                return Err("Nhập tên task con.".into());
            }
            let tracker_id = self.tracker.ok_or("Chọn tracker cho task con.")?;
            if comments.is_empty() {
                comments = subject.to_string();
            }
            let key = new_key();
            plan.subtasks.push(SubtaskDraft {
                key: key.clone(),
                parent_id: issue.id,
                parent_subject: issue.subject.clone(),
                project_id: issue.project_id,
                project_name: issue.project_name.clone(),
                tracker_id,
                subject: subject.to_string(),
                start_date: None,
                custom_fields: Vec::new(),
            });
            Target::NewSubtask { key }
        } else {
            Target::Issue {
                issue_id: issue.id,
                label: format!("#{} {}", issue.id, issue.subject),
            }
        };
        plan.items.push(PlanItem {
            id: new_key(),
            date,
            target,
            hours,
            activity_id: Some(activity),
            comments,
            kind: ItemKind::Work,
        });
        Ok(plan)
    }
}

/// Recurring work as one write.
pub fn recurring_plan(entries: &[FixedEntry], settings: &Settings) -> WritePlan {
    let items = entries.iter().map(|e| recurring_item(e, settings, e.hours));
    WritePlan {
        items: items.collect(),
        ..WritePlan::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 10, 26).unwrap()
    }

    fn issue() -> IssueBrief {
        IssueBrief {
            id: 42,
            subject: "Quản lý công nợ".into(),
            project_id: 1,
            project_name: "ABC".into(),
            tracker: "Feature".into(),
            status: "New".into(),
            parent_id: None,
        }
    }

    #[test]
    fn the_form_says_what_is_wrong() {
        let settings = Settings {
            subtask_tracker_id: Some(5),
            ..Settings::default()
        };
        let mut entry = Entry::new(&settings, 2.5);
        assert_eq!(entry.hours, "2.5");
        assert_eq!(Entry::new(&settings, 0.0).hours, "1");
        let wrong = |e: &Entry| e.write_plan(date()).unwrap_err();
        assert_eq!(wrong(&entry), "Chọn issue để ghi vào.");
        entry.new_subtask = true;
        assert_eq!(wrong(&entry), "Chọn issue cha của task con.");
        entry.issue = Some(issue());
        for (typed, said) in [
            ("", "Nhập số giờ, ví dụ 2 hoặc 1.5."),
            ("hai", "Nhập số giờ, ví dụ 2 hoặc 1.5."),
            ("0", "Số giờ phải lớn hơn 0 và không quá 24."),
            ("25", "Số giờ phải lớn hơn 0 và không quá 24."),
        ] {
            entry.hours = typed.into();
            assert_eq!(wrong(&entry), said, "{typed}");
        }
        entry.hours = "1,5".into();
        assert_eq!(wrong(&entry), "Chọn hoạt động.");
        entry.activity = Some(9);
        assert_eq!(wrong(&entry), "Nhập tên task con.");
        entry.subject = " Sửa feedback ".into();
        entry.tracker = None;
        assert_eq!(wrong(&entry), "Chọn tracker cho task con.");
        entry.tracker = Some(5);
        entry.refused = vec![7];

        let plan = entry.write_plan(date()).unwrap();
        assert_eq!(plan.subtasks[0].subject, "Sửa feedback");
        assert_eq!(
            (plan.subtasks[0].parent_id, plan.subtasks[0].tracker_id),
            (42, 5)
        );
        let item = &plan.items[0];
        assert_eq!((item.hours, item.comments.as_str()), (1.5, "Sửa feedback"));
        assert_eq!(
            item.target,
            Target::NewSubtask {
                key: plan.subtasks[0].key.clone()
            }
        );
        assert_eq!(plan.replaces, [7]);

        entry.new_subtask = false;
        entry.comments = " Họp ".into();
        let plan = entry.write_plan(date()).unwrap();
        assert!(plan.subtasks.is_empty());
        assert_eq!(plan.items[0].comments, "Họp");
        assert!(
            matches!(&plan.items[0].target, Target::Issue { issue_id: 42, label } if label == "#42 Quản lý công nợ")
        );
    }

    #[test]
    fn recurring_work_is_one_write() {
        let entry = FixedEntry {
            id: "daily".into(),
            date: date(),
            issue_id: 9,
            label: "#9 Họp daily".into(),
            hours: 0.5,
            activity_id: None,
            comments: String::new(),
        };
        let settings = Settings {
            default_activity_id: Some(3),
            ..Settings::default()
        };
        let plan = recurring_plan(&[entry], &settings);
        assert_eq!(plan.items[0].id, "rec|daily|2026-10-26");
        assert_eq!(plan.items[0].comments, "Họp daily");
        assert_eq!(plan.items[0].activity_id, Some(3));
    }
}
