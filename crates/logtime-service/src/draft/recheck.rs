//! Redmine may have changed since the report was analysed.

use std::collections::HashSet;

use chrono::NaiveDate;
use logtime_core::Settings;
use redmine_client::TimeEntry;

use super::{Draft, item_id, recurring_id};
use crate::report::{drop_logged, plan_days};

impl Draft {
    /// Works the days out again from what Redmine holds now; the user's choices stay. Work found
    /// logged is dropped, and only a new analysis brings it back. True when a write would now
    /// send something else.
    pub fn recheck(&mut self, logged: &[TimeEntry], settings: &Settings, today: NaiveDate) -> bool {
        let Some(old) = self.view.clone() else {
            return false;
        };
        let before = self.pending();
        // What this report wrote is counted by its rows.
        let mut others = logged.to_vec();
        others.retain(|e| !self.entries.contains(&e.id));

        let mut view = old.clone();
        let mut dropped = drop_logged(&mut view.analysis, &others, settings);
        for (task, was) in view.analysis.tasks.iter_mut().zip(&old.analysis.tasks) {
            let written = |date| self.written.contains_key(&item_id(&task.key, date));
            let left: HashSet<_> = task.days.iter().map(|d| d.date).collect();
            task.days = was.days.clone();
            task.days
                .retain(|d| left.contains(&d.date) || written(d.date));
            if let Some(days) = dropped.get_mut(&task.key) {
                days.retain(|d| !written(d.date));
            }
        }
        for t in &mut view.tasks {
            let tasks = &view.analysis.tasks;
            if let Some(task) = tasks.iter().find(|x| x.key == t.task.key) {
                t.task = task.clone();
            }
            t.duplicates
                .extend(dropped.remove(&t.task.key).unwrap_or_default());
        }

        plan_days(&mut view, &others, settings, today);
        let same = |list: &[_], id: &str| {
            let mut ids = list.iter();
            ids.any(|f: &logtime_core::recurring::FixedEntry| recurring_id(&f.id, f.date) == id)
        };
        for f in &old.recurring {
            let id = recurring_id(&f.id, f.date);
            if self.written.contains_key(&id) && !same(&view.recurring, &id) {
                view.recurring.push(f.clone());
            }
        }
        let new = Self::unticked(&view)
            .into_iter()
            .filter(|id| !same(&old.recurring, id));
        self.off.extend(new);
        self.view = Some(view);
        self.pending() != before
    }
}
