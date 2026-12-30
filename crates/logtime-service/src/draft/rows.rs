//! The lines of the result: tasks, leave and recurring work, with their hours and ticks.

use std::collections::BTreeSet;

use ai_bridge::report::{self, DayPlan};
use chrono::NaiveDate;
use logtime_core::recurring::FixedEntry;

use super::{Draft, EPS, item_id, leave_id, recurring_id};

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub id: String,
    pub date: NaiveDate,
    pub hours: f64,
    /// Ticked to be written.
    pub on: bool,
    /// Already on Redmine from an earlier write of this report.
    pub written: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LeaveRow {
    pub kind: Option<String>,
    pub row: Row,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecurringRow {
    pub entry: FixedEntry,
    pub row: Row,
}

impl Draft {
    fn planned_dates(&self) -> BTreeSet<NaiveDate> {
        let days = self.view.iter().flat_map(|v| &v.days);
        days.map(|d| d.date).collect()
    }

    /// The split of each day among the ticked tasks, after the ticked recurring work.
    fn split(&self) -> Vec<DayPlan> {
        let Some(view) = &self.view else {
            return Vec::new();
        };
        let fixed: Vec<FixedEntry> = view
            .recurring
            .iter()
            .filter_map(|f| {
                let id = recurring_id(&f.id, f.date);
                (!self.off.contains(&id)).then(|| FixedEntry {
                    hours: self.edits.get(&id).copied().unwrap_or(f.hours),
                    ..f.clone()
                })
            })
            .collect();
        let mut analysis = view.analysis.clone();
        for t in &mut analysis.tasks {
            t.days
                .retain(|d| !self.off.contains(&item_id(&t.key, d.date)));
        }
        report::plan(&analysis, &view.days, &fixed, &[])
    }

    fn row(&self, id: String, date: NaiveDate, planned: f64) -> Row {
        let on = !self.off.contains(&id);
        let written = self.written.get(&id);
        let hours = match written {
            Some(hours) => *hours,
            None if on => self.edits.get(&id).copied().unwrap_or(planned),
            None => 0.0,
        };
        Row {
            written: written.is_some(),
            id,
            date,
            hours,
            on,
        }
    }

    /// Hours of a task on each reported day: what the user typed, else the planner's split.
    pub fn rows(&self, key: &str) -> Vec<Row> {
        let Some(view) = &self.view else {
            return Vec::new();
        };
        let planned = self.planned_dates();
        let split = self.split();
        let allocations = || split.iter().flat_map(|p| &p.allocations);
        view.analysis
            .tasks
            .iter()
            .filter(|t| t.key == key)
            .flat_map(|t| &t.days)
            .filter(|d| planned.contains(&d.date))
            .map(|d| {
                let hours = allocations()
                    .find(|a| a.task == key && a.date == d.date)
                    .map_or(0.0, |a| a.hours);
                self.row(item_id(key, d.date), d.date, hours)
            })
            .collect()
    }

    pub fn leave_rows(&self) -> Vec<LeaveRow> {
        let planned = self.planned_dates();
        self.view
            .iter()
            .flat_map(|v| &v.analysis.leave)
            .filter(|l| planned.contains(&l.date))
            .map(|l| {
                let mut row = self.row(leave_id(l.date), l.date, l.hours);
                // A day off keeps its hours when unticked: they are not up for editing.
                row.hours = self.written.get(&row.id).copied().unwrap_or(l.hours);
                LeaveRow {
                    kind: l.kind.clone(),
                    row,
                }
            })
            .collect()
    }

    pub fn recurring_rows(&self) -> Vec<RecurringRow> {
        let planned = self.planned_dates();
        self.view
            .iter()
            .flat_map(|v| &v.recurring)
            .filter(|f| planned.contains(&f.date))
            .map(|f| RecurringRow {
                row: self.row(recurring_id(&f.id, f.date), f.date, f.hours),
                entry: f.clone(),
            })
            .collect()
    }

    pub(super) fn every_row(&self) -> Vec<Row> {
        let tasks = self.view.iter().flat_map(|v| &v.tasks);
        let mut rows: Vec<Row> = tasks.flat_map(|t| self.rows(&t.task.key)).collect();
        rows.extend(self.leave_rows().into_iter().map(|l| l.row));
        rows.extend(self.recurring_rows().into_iter().map(|r| r.row));
        rows
    }

    /// Every entry that can still be ticked, for "Chọn tất cả".
    pub fn all_ids(&self) -> Vec<String> {
        let rows = self.every_row().into_iter();
        rows.filter(|r| !r.written).map(|r| r.id).collect()
    }

    /// Everything that can be ticked is.
    pub fn all_ticked(&self) -> bool {
        self.all_ids().iter().all(|id| !self.off.contains(id))
    }

    /// What a write would send now: ticked entries with hours, not yet on Redmine.
    pub(super) fn pending(&self) -> Vec<Row> {
        let rows = self.every_row().into_iter();
        rows.filter(|r| r.on && !r.written && r.hours > EPS)
            .collect()
    }

    pub fn count(&self) -> usize {
        self.pending().len()
    }

    pub fn total_hours(&self) -> f64 {
        self.pending().iter().map(|r| r.hours).sum()
    }
}
