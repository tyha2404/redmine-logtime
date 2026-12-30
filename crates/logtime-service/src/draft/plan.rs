//! What a write sends: new sub-tasks, time entries and the refused ones it replaces.

use chrono::{Datelike as _, NaiveDate};
use logtime_core::leave::{self, Span};
use logtime_core::recurring::FixedEntry;
use logtime_core::{LeaveType, Settings};
use logtime_engine::model::{ItemKind, PlanItem, SubtaskDraft, Target, WritePlan};

use super::{Context, Draft, EPS, recurring_id};
use crate::leave::day_off;
use crate::{Failure, LeaveParent};

/// "Họp daily" from "#123 Họp daily".
pub fn subject_of(label: &str) -> &str {
    let rest = label
        .strip_prefix('#')
        .map(|r| r.trim_start_matches(|c: char| c.is_ascii_digit()));
    rest.map_or(label, str::trim_start)
}

/// The time entry of a recurring task on its day.
pub(super) fn recurring_item(entry: &FixedEntry, settings: &Settings, hours: f64) -> PlanItem {
    let comments = match entry.comments.trim() {
        "" => subject_of(&entry.label),
        comment => comment,
    };
    PlanItem {
        id: recurring_id(&entry.id, entry.date),
        date: entry.date,
        target: Target::Issue {
            issue_id: entry.issue_id,
            label: entry.label.clone(),
        },
        hours,
        activity_id: entry.activity_id.or(settings.default_activity_id),
        comments: comments.to_string(),
        kind: ItemKind::Work,
    }
}

/// A day off still to write.
struct DayOff<'a> {
    kind: &'a LeaveType,
    date: NaiveDate,
    hours: f64,
    id: String,
}

impl Draft {
    /// The kind of each: the reported one, else the first set up.
    fn days_off<'a>(&self, settings: &'a Settings) -> Vec<DayOff<'a>> {
        let types = &settings.leave_types;
        self.leave_rows()
            .into_iter()
            .filter(|l| l.row.on && !l.row.written)
            .filter_map(|l| {
                let named = types.iter().find(|t| Some(&t.key) == l.kind.as_ref());
                Some(DayOff {
                    kind: named.or_else(|| types.first())?,
                    date: l.row.date,
                    hours: l.row.hours,
                    id: l.row.id,
                })
            })
            .collect()
    }

    /// The month parents to look up before the plan can be built: (project, date).
    pub fn leave_needed(&self, settings: &Settings) -> Vec<(u32, NaiveDate)> {
        let days = self.days_off(settings).into_iter();
        days.map(|d| (d.kind.project_id, d.date)).collect()
    }

    /// The entries and new sub-tasks to send. `parents` answers `leave_needed`.
    pub fn write_plan(
        &self,
        context: &Context,
        parents: &[LeaveParent],
    ) -> Result<WritePlan, Failure> {
        if let Some(blocker) = self.blocker(context) {
            return Err(Failure::new("blocked", blocker));
        }
        let mut plan = WritePlan::default();
        self.add_work(&mut plan, context);
        self.add_recurring(&mut plan, context.settings);
        self.add_leave(&mut plan, context.settings, parents)?;
        plan.replaces = plan
            .items
            .iter()
            .filter_map(|i| self.refused.get(&i.id).copied())
            .collect();
        Ok(plan)
    }

    fn add_work(&self, plan: &mut WritePlan, context: &Context) {
        for t in self.tasks_to_write() {
            let key = &t.task.key;
            let choice = &self.choices[key];
            let parent = choice.parent.as_ref().expect("checked by the blocker");
            let target = match &choice.subtask {
                Some(sub) => Target::Issue {
                    issue_id: sub.id,
                    label: format!("#{} {}", sub.id, sub.subject),
                },
                None => {
                    plan.subtasks.push(SubtaskDraft {
                        key: choice.sub_key.clone(),
                        parent_id: parent.id,
                        parent_subject: parent.subject.clone(),
                        project_id: parent.project_id,
                        project_name: parent.project_name.clone(),
                        tracker_id: context.tracker_id.expect("checked by the blocker"),
                        subject: choice.subject.trim().to_string(),
                        start_date: None,
                        custom_fields: context.values.get(key).cloned().unwrap_or_default(),
                    });
                    Target::NewSubtask {
                        key: choice.sub_key.clone(),
                    }
                }
            };
            let comments = match t.task.comment.as_str() {
                "" => &t.task.text,
                comment => comment,
            };
            let rows = self.rows(key).into_iter();
            for row in rows.filter(|r| r.on && !r.written && r.hours > EPS) {
                plan.items.push(PlanItem {
                    id: row.id,
                    date: row.date,
                    target: target.clone(),
                    hours: row.hours,
                    activity_id: choice.activity.or(context.settings.default_activity_id),
                    comments: comments.to_string(),
                    kind: ItemKind::Work,
                });
            }
        }
    }

    fn add_recurring(&self, plan: &mut WritePlan, settings: &Settings) {
        let rows = self.recurring_rows().into_iter();
        for r in rows.filter(|r| r.row.on && !r.row.written && r.row.hours > EPS) {
            plan.items
                .push(recurring_item(&r.entry, settings, r.row.hours));
        }
    }

    /// Each day off becomes its own issue under HR's parent for that month.
    fn add_leave(
        &self,
        plan: &mut WritePlan,
        settings: &Settings,
        parents: &[LeaveParent],
    ) -> Result<(), Failure> {
        for day in self.days_off(settings) {
            let found = parents.iter().find(|p| {
                p.project_id == day.kind.project_id
                    && leave::mentions_month(&p.subject, day.date.year(), day.date.month())
            });
            let Some(parent) = found else {
                let month = day.date.format("%m/%Y");
                let message = format!("Chưa tìm được task cha nghỉ phép tháng {month}.");
                return Err(Failure::new("no_leave_parent", message));
            };
            let span = Span::of_hours(day.hours, settings.hours_per_day);
            let (date, hours) = (day.date, day.hours);
            let (subtask, item) = day_off(settings, day.kind, parent, day.id, date, hours, span);
            plan.subtasks.push(subtask);
            plan.items.push(item);
        }
        Ok(())
    }
}
