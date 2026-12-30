//! What the user settles for each task, hour and tick.

use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering};

use chrono::NaiveDate;

use super::{Draft, recurring_id};
use crate::{IssueBrief, ReportView, TaskView};

/// What the user decided for one task of the report.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub parent: Option<IssueBrief>,
    /// The existing sub-task to log on; None creates one named `subject`.
    pub subtask: Option<IssueBrief>,
    pub subject: String,
    /// Idempotency key of the new sub-task, renewed when its parent or name changes.
    pub sub_key: String,
    /// Time-entry activity picked by the agent or the user; None uses the default.
    pub activity: Option<u32>,
}

/// A key no other write of this app has used.
pub(crate) fn new_key() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    format!(
        "{:x}-{:x}-{:x}",
        now.as_nanos(),
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )
}

impl Draft {
    /// A new analysis, before the user changes anything.
    pub fn adopt(&mut self, view: Option<ReportView>) {
        let text = std::mem::take(&mut self.text);
        *self = Draft {
            text,
            ..Draft::default()
        };
        let Some(view) = view else {
            return;
        };
        for t in &view.tasks {
            let subject = match t.task.subtask_subject.as_str() {
                "" => t.task.text.clone(),
                named => named.to_string(),
            };
            let choice = Choice {
                parent: t.parent.clone(),
                subtask: t.existing_subtask.clone(),
                subject,
                sub_key: new_key(),
                activity: t.task.activity_id,
            };
            self.choices.insert(t.task.key.clone(), choice);
        }
        self.off = Self::unticked(&view);
        self.view = Some(view);
    }

    /// Recurring work on a day without a report, or one that only tells of leave, starts
    /// unticked: only the user can say it took place.
    pub(super) fn unticked(view: &ReportView) -> HashSet<String> {
        let analysis = &view.analysis;
        let only_leave = |date: NaiveDate| {
            let mut tasks = analysis.tasks.iter().flat_map(|t| &t.days);
            analysis.unwritten_leave.iter().any(|l| l.date == date)
                && !tasks.any(|d| d.date == date)
                && !analysis.unmatched.iter().any(|u| u.date == date)
        };
        view.recurring
            .iter()
            .filter(|f| view.missing.contains(&f.date) || only_leave(f.date))
            .map(|f| recurring_id(&f.id, f.date))
            .collect()
    }

    pub fn view(&self) -> Option<&ReportView> {
        self.view.as_ref()
    }

    pub fn task(&self, key: &str) -> Option<&TaskView> {
        self.view.as_ref()?.tasks.iter().find(|t| t.task.key == key)
    }

    pub fn choice(&self, key: &str) -> Option<&Choice> {
        self.choices.get(key)
    }

    /// Another parent: a new sub-task under it, and the complaint about the parent is gone.
    pub fn set_parent(&mut self, key: &str, parent: IssueBrief) {
        if let Some(choice) = self.choices.get_mut(key) {
            choice.parent = Some(parent);
            choice.subtask = None;
            choice.sub_key = new_key();
        }
        if let Some(view) = &mut self.view {
            for t in view.tasks.iter_mut().filter(|t| t.task.key == key) {
                t.problems.retain(|p| !p.contains("task cha"));
            }
        }
    }

    /// An existing sub-task, or None to create one.
    pub fn set_subtask(&mut self, key: &str, subtask: Option<IssueBrief>) {
        if let Some(choice) = self.choices.get_mut(key) {
            choice.subtask = subtask;
        }
    }

    pub fn set_subject(&mut self, key: &str, subject: &str) {
        if let Some(choice) = self.choices.get_mut(key) {
            choice.subject = subject.to_string();
            choice.sub_key = new_key();
        }
    }

    pub fn set_activity(&mut self, key: &str, activity: Option<u32>) {
        if let Some(choice) = self.choices.get_mut(key) {
            choice.activity = activity;
        }
    }

    pub fn set_hours(&mut self, id: &str, hours: f64) {
        self.edits.insert(id.to_string(), hours);
    }

    pub fn set_on(&mut self, ids: &[String], on: bool) {
        for id in ids {
            if on {
                self.off.remove(id);
            } else {
                self.off.insert(id.clone());
            }
        }
    }
}
