//! Leave on Redmine: a day off is a new issue under HR's parent for that month.

use chrono::{Datelike as _, NaiveDate};
use logtime_core::leave::{self, Span, classify_project, mentions_month, name_from_subject};
use logtime_core::{LeaveType, Settings, default_allowance};
use logtime_engine::model::{ItemKind, PlanItem, SubtaskDraft, Target, WritePlan};
use redmine_client::{Activity, Project, TimeEntry};

use crate::draft::new_key;

use crate::{Failure, Service};

#[derive(Debug, Clone, PartialEq)]
pub struct LeaveParent {
    pub id: u32,
    pub subject: String,
    pub project_id: u32,
    pub project_name: String,
    /// Leave issues use the parent's tracker.
    pub tracker_id: u32,
}

/// The new issue under `parent` and the logtime `id` on it.
pub(crate) fn day_off(
    settings: &Settings,
    kind: &LeaveType,
    parent: &LeaveParent,
    id: String,
    date: NaiveDate,
    hours: f64,
    span: Span,
) -> (SubtaskDraft, PlanItem) {
    let key = new_key();
    let subtask = SubtaskDraft {
        key: key.clone(),
        parent_id: parent.id,
        parent_subject: parent.subject.clone(),
        project_id: parent.project_id,
        project_name: parent.project_name.clone(),
        tracker_id: parent.tracker_id,
        subject: leave::subject(&settings.leave_name, &kind.verb, date, span),
        start_date: Some(date),
        custom_fields: Vec::new(),
    };
    let item = PlanItem {
        id,
        date,
        target: Target::NewSubtask { key },
        hours,
        activity_id: kind.activity_id.or(settings.default_activity_id),
        comments: leave::comment(&kind.label, span),
        kind: ItemKind::Leave,
    };
    (subtask, item)
}

/// What the leave projects of this Redmine look like.
#[derive(Debug, Clone, PartialEq)]
pub struct LeaveSetup {
    pub types: Vec<LeaveType>,
    /// Name prefix learnt from the user's own past leave issues, if any.
    pub name: Option<String>,
}

impl Service {
    /// The parent issue HR opened in `project_id` for the month of `date`.
    pub async fn leave_parent(
        &self,
        project_id: u32,
        date: NaiveDate,
    ) -> Result<LeaveParent, Failure> {
        let settings = self.settings();
        let client = self.client(None, None, settings.accept_invalid_certs)?;
        let found = client
            .top_level_issues(project_id)
            .await?
            .into_iter()
            .find(|i| mentions_month(&i.subject, date.year(), date.month()));
        found
            .map(|i| LeaveParent {
                id: i.id,
                subject: i.subject,
                project_id: i.project.id,
                project_name: i.project.name,
                tracker_id: i.tracker.id,
            })
            .ok_or_else(|| {
                let project = settings
                    .leave_types
                    .iter()
                    .find(|t| t.project_id == project_id)
                    .map(|t| t.project_name.clone())
                    .unwrap_or_else(|| format!("project #{project_id}"));
                Failure::new(
                    "no_leave_parent",
                    format!(
                        "Chưa có task cha nghỉ phép tháng {:02}/{} trong {project}. HR thường tạo vào đầu tháng; khi có rồi thử lại.",
                        date.month(),
                        date.year()
                    ),
                )
            })
    }

    /// Finds the leave projects (named "… Leave" or "Nghỉ …"), the activity matching each, and how
    /// the user names themselves in leave subjects.
    pub async fn discover_leave(&self) -> Result<LeaveSetup, Failure> {
        let client = self.redmine()?;
        let projects = client.projects().await?;
        let activities = client.time_entry_activities().await?;
        let active = || activities.iter().filter(|a| a.active);
        let kind = |project: &Project| {
            let (key, label, verb) = classify_project(&project.name)?;
            let same = |a: &&Activity| classify_project(&a.name).is_some_and(|c| c.0 == key);
            let activity = active()
                .find(|a| a.name.eq_ignore_ascii_case(&project.name))
                .or_else(|| active().find(same));
            Some(LeaveType {
                key: key.into(),
                label: label.into(),
                project_id: project.id,
                project_name: project.name.clone(),
                activity_id: activity.map(|a| a.id),
                verb: verb.into(),
                days_per_year: default_allowance(key),
            })
        };
        let mut types: Vec<LeaveType> = projects.iter().filter_map(kind).collect();
        if types.is_empty() {
            return Err(Failure::new(
                "no_leave_project",
                "Không thấy project nghỉ phép nào (tên có “Leave” hoặc “Nghỉ”) trong các project bạn xem được.",
            ));
        }
        let usual = ["annual", "sick", "unpaid"];
        types.sort_by_key(|t| {
            usual
                .iter()
                .position(|k| *k == t.key)
                .unwrap_or(usual.len())
        });

        let mut name = None;
        for kind in &types {
            let issues = client.my_recent_issues(kind.project_id).await?;
            let mut mine = issues.iter().filter(|i| i.parent.is_some());
            name = mine.find_map(|i| name_from_subject(&i.subject));
            if name.is_some() {
                break;
            }
        }
        Ok(LeaveSetup { types, name })
    }

    /// The user's time on leave projects during `year`, oldest first.
    pub async fn leave_entries(&self, year: i32) -> Result<Vec<TimeEntry>, Failure> {
        let client = self.redmine()?;
        let day = |month, day| {
            NaiveDate::from_ymd_opt(year, month, day)
                .ok_or_else(|| Failure::new("bad_year", "Năm không hợp lệ."))
        };
        let (from, to) = (day(1, 1)?, day(12, 31)?);
        let mut entries = Vec::new();
        for kind in self.settings().leave_types {
            let project = kind.project_id;
            let found = client.my_time_entries_in(Some(project), from, to).await?;
            // The filter includes sub-projects; keep only this kind's own project.
            entries.extend(found.into_iter().filter(|e| e.project.id == project));
        }
        entries.sort_by_key(|e| e.spent_on);
        Ok(entries)
    }

    /// One day off of the kind `key`, to confirm: a new issue under HR's parent for that month,
    /// and its hours. An empty `subject` takes the usual one.
    pub async fn leave_plan(
        &self,
        key: &str,
        date: NaiveDate,
        span: Span,
        subject: &str,
    ) -> Result<WritePlan, Failure> {
        let settings = self.settings();
        let mut kinds = settings.leave_types.iter();
        let Some(kind) = kinds.find(|k| k.key == key) else {
            let message = "Loại nghỉ này không còn trong Cài đặt. Chọn loại khác.";
            return Err(Failure::new("no_leave_type", message));
        };
        let parent = self.leave_parent(kind.project_id, date).await?;
        let hours = span.hours(settings.hours_per_day);
        let id = new_key();
        let (mut subtask, item) = day_off(&settings, kind, &parent, id, date, hours, span);
        if !subject.trim().is_empty() {
            subtask.subject = subject.trim().into();
        }
        Ok(WritePlan {
            subtasks: vec![subtask],
            items: vec![item],
            ..Default::default()
        })
    }
}
