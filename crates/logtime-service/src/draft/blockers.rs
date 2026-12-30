//! Why the write button is off.

use std::collections::BTreeSet;

use chrono::NaiveDate;

use super::{Context, Draft, EPS};
use crate::TaskView;

impl Draft {
    /// Tasks with entries still to write, in report order.
    pub(super) fn tasks_to_write(&self) -> Vec<&TaskView> {
        let pending: BTreeSet<String> = self.pending().into_iter().map(|r| r.id).collect();
        let tasks = self.view.iter().flat_map(|v| &v.tasks);
        tasks
            .filter(|t| {
                self.rows(&t.task.key)
                    .iter()
                    .any(|r| pending.contains(&r.id))
            })
            .collect()
    }

    /// Tasks with entries still ticked but no parent.
    pub fn parentless_count(&self) -> usize {
        let tasks = self.tasks_to_write().into_iter();
        tasks
            .filter(|t| self.choice(&t.task.key).is_none_or(|c| c.parent.is_none()))
            .count()
    }

    /// Unticks every entry of the tasks without a parent. The other ticked entries are pinned
    /// first, so they stay as planned and the freed hours are left for a later analysis.
    pub fn drop_parentless(&mut self) {
        let mut drop = Vec::new();
        let mut pin = Vec::new();
        for t in self.view.iter().flat_map(|v| &v.tasks) {
            let parentless = self.choice(&t.task.key).is_none_or(|c| c.parent.is_none());
            for row in self.rows(&t.task.key) {
                if !row.on || row.written {
                    continue;
                }
                if parentless {
                    drop.push(row.id);
                } else {
                    pin.push((row.id, row.hours));
                }
            }
        }
        if drop.is_empty() {
            return;
        }
        self.edits.extend(pin);
        self.set_on(&drop, false);
    }

    /// A day cannot hold more than 24h: Redmine's hours, what was written here, what is ticked.
    fn overfull_day(&self) -> Option<NaiveDate> {
        let rows = self.every_row();
        let view = self.view.as_ref()?;
        view.days.iter().find_map(|d| {
            let planned: f64 = rows
                .iter()
                .filter(|r| r.date == d.date && (r.on || r.written))
                .map(|r| r.hours)
                .sum();
            (d.existing_hours + planned > 24.0 + EPS).then_some(d.date)
        })
    }

    pub fn blocker(&self, context: &Context) -> Option<String> {
        let tasks = self.tasks_to_write();
        let new: Vec<_> = tasks
            .iter()
            .filter_map(|t| Some((t, self.choice(&t.task.key)?)))
            .filter(|(_, c)| c.subtask.is_none())
            .collect();
        let parentless = self.parentless_count();
        if parentless > 0 {
            return Some(format!("{parentless} việc chưa có task cha."));
        }
        if new.iter().any(|(_, c)| c.subject.trim().is_empty()) {
            return Some("Nhập tên cho task con mới.".into());
        }
        if !new.is_empty() && context.tracker_id.is_none() {
            return Some("Chưa chọn tracker cho task con trong Cài đặt.".into());
        }
        let blank = new
            .iter()
            .filter_map(|(t, _)| context.values.get(&t.task.key))
            .flatten()
            .find(|v| v.is_blank());
        if let Some(field) = blank {
            return Some(format!("Chọn {} cho task con mới.", field.name));
        }
        if self.pending().iter().any(|r| r.hours > 24.0) {
            return Some("Số giờ mỗi ngày phải từ 0 đến 24.".into());
        }
        if let Some(date) = self.overfull_day() {
            let day = date.format("%d/%m");
            return Some(format!("Ngày {day} vượt 24h, hãy giảm số giờ."));
        }
        let leave = self.leave_rows();
        if context.settings.leave_types.is_empty()
            && leave.iter().any(|l| l.row.on && !l.row.written)
        {
            return Some("Báo cáo có ngày nghỉ nhưng chưa cài nghỉ phép trong Cài đặt (mục Nghỉ phép, “Tìm trên Redmine”).".into());
        }
        (self.count() == 0).then(|| "Không có giờ nào để ghi.".into())
    }
}
