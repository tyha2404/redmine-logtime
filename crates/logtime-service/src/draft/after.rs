//! What is kept once Redmine has answered, and the line on top of the result.

use chrono::NaiveDate;
use logtime_engine::model::{Batch, OpPayload, OpStatus};

use super::{Draft, hours_text};
use crate::Learned;

/// What a write changed in the draft.
#[derive(Debug, Clone, PartialEq)]
pub struct Written {
    /// Time entries now on Redmine from this write.
    pub done: usize,
    pub failed: usize,
    /// Nothing is left to write: the result is gone.
    pub finished: bool,
    pub learned: Vec<Learned>,
}

impl Draft {
    /// Whether `batch` has since written something it could not write before.
    pub fn waits_for(&self, batch: &Batch) -> bool {
        let done = batch.ops.iter().filter(|o| o.status == OpStatus::Done);
        done.into_iter()
            .any(|o| self.refused.values().any(|id| *id == o.id))
    }

    /// Records what a write put on Redmine. Once nothing is left, the result closes.
    pub fn after_write(&mut self, batch: &Batch) -> Written {
        let before = self.written.clone();
        let (mut done, mut failed) = (0, 0);
        for op in &batch.ops {
            let OpPayload::CreateTimeEntry(item) = &op.payload else {
                continue;
            };
            match op.status {
                OpStatus::Done => {
                    self.written.insert(item.id.clone(), item.hours);
                    self.entries.extend(op.result_id);
                    self.refused.remove(&item.id);
                    done += 1;
                }
                OpStatus::Failed => {
                    self.refused.insert(item.id.clone(), op.id);
                    failed += 1;
                }
                _ => {}
            }
        }
        if done == 0 {
            return Written {
                done,
                failed,
                finished: false,
                learned: Vec::new(),
            };
        }
        // Each newly written task's parent and sub-task, for the next report.
        let tasks = self.view.iter().flat_map(|v| &v.tasks);
        let learned = tasks
            .filter_map(|t| {
                let choice = self.choices.get(&t.task.key)?;
                let parent = choice.parent.as_ref()?;
                let newly = |id: &String| self.written.contains_key(id) && !before.contains_key(id);
                if !self.rows(&t.task.key).iter().any(|r| newly(&r.id)) {
                    return None;
                }
                let created = batch.ops.iter().find_map(|o| match &o.payload {
                    OpPayload::CreateSubtask(s) if s.key == choice.sub_key => o.result_id,
                    _ => None,
                });
                let sub = choice.subtask.as_ref();
                Some(Learned {
                    text: t.task.text.clone(),
                    parent_id: parent.id,
                    parent_subject: parent.subject.clone(),
                    subtask_id: sub.map(|s| s.id).or(created),
                    subtask_subject: sub
                        .map_or_else(|| choice.subject.trim().to_string(), |s| s.subject.clone()),
                    project_hint: t.task.project_hint.clone(),
                    comment: t.task.comment.clone(),
                })
            })
            .collect();
        let finished = self.pending().is_empty();
        if finished {
            self.adopt(None);
        }
        Written {
            done,
            failed,
            finished,
            learned,
        }
    }

    /// One line on top of the result.
    pub fn summary_line(&self) -> String {
        let Some(view) = &self.view else {
            return String::new();
        };
        let day = |d: NaiveDate| d.format("%d/%m").to_string();
        let (from, to) = (view.analysis.period_from, view.analysis.period_to);
        let scope = match view.day {
            Some(_) => String::new(),
            None if from == to => format!("Báo cáo ngày {}: ", day(from)),
            None => format!("Báo cáo từ {} đến {}: ", day(from), day(to)),
        };
        let mut parts = vec![match self.count() {
            0 => format!("{scope}chưa chọn gì để ghi"),
            count => format!(
                "{scope}{count} logtime, {} sẽ được ghi",
                hours_text(self.total_hours())
            ),
        }];
        let leave = self.leave_rows().len();
        if leave > 0 {
            parts.push(format!("{leave} ngày nghỉ phép"));
        }
        let duplicates = view
            .tasks
            .iter()
            .filter(|t| t.task.days.is_empty() && !t.duplicates.is_empty())
            .count();
        if duplicates > 0 {
            parts.push(format!("{duplicates} việc trùng đã bỏ qua"));
        }
        let mut line = parts.join(", ") + ".";
        if !view.skipped_future.is_empty() {
            let dates: Vec<String> = view.skipped_future.iter().map(|d| day(*d)).collect();
            line += &format!(" Bỏ qua {} vì chưa tới.", dates.join(", "));
        }
        let mut chars = line.chars();
        match chars.next() {
            Some(first) => first.to_uppercase().chain(chars).collect(),
            None => line,
        }
    }
}
