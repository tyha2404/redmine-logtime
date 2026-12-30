//! From the result to Redmine: the plan to confirm, and what is kept afterwards.

use gpui_kit::*;
use logtime_service::model::Batch;

use super::report::{Confirm, Report};
use crate::field_form::refused_subtasks;
use crate::{model, runtime};

impl Report {
    /// Reads Redmine's hours again, then builds the plan and asks for confirmation. Stops when
    /// the hours changed: they are to be seen first.
    pub fn prepare(&mut self, cx: &mut Context<Self>) {
        if self.preparing || self.running() || self.draft.view().is_none() {
            return;
        }
        self.preparing = true;
        self.fresh.changed = false;
        self.error = None;
        self.done = None;
        self.read_hours(cx, |report, answer, cx| match answer {
            Ok(false) => report.confirm(cx),
            Ok(true) => {
                report.preparing = false;
                cx.notify();
            }
            Err(failure) => {
                report.preparing = false;
                report.fail(failure, cx);
            }
        });
    }

    /// Looks up HR's month parents first.
    fn confirm(&mut self, cx: &mut Context<Self>) {
        let service = model::service(cx);
        let settings = service.settings();
        let needed = self.draft.leave_needed(&settings);
        cx.spawn(async move |report, cx| {
            let parents = runtime::run(async move {
                let mut parents = Vec::new();
                for (project, date) in needed {
                    parents.push(service.leave_parent(project, date).await?);
                }
                Ok(parents)
            })
            .await;
            let _ = report.update(cx, |report, cx| {
                report.preparing = false;
                let plan = parents.and_then(|parents| {
                    let values = report.fields.read(cx).values();
                    let context = report.context(&settings, &values);
                    report.draft.write_plan(&context, &parents)
                });
                match plan {
                    Ok(plan) => cx.emit(Confirm(plan)),
                    Err(failure) => report.fail(failure, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Records what reached Redmine, remembers the chosen tasks and drops the saved analysis so
    /// a restart cannot write it twice.
    pub fn after_write(&mut self, batch: &Batch, cx: &mut Context<Self>) {
        // A refusal tells which fields the remaining tasks have to ask for.
        if !refused_subtasks(&batch.ops).is_empty() {
            self.fields.update(cx, |form, cx| form.reload(cx));
        }
        let written = self.draft.after_write(batch);
        self.edit(|_| {}, cx);
        if written.done > 0 {
            let failed = match written.failed {
                0 => String::new(),
                n => format!(" {n} mục lỗi chưa ghi."),
            };
            let done = format!("Đã ghi {} logtime lên Redmine.{failed}", written.done);
            self.done = Some(done.into());
            let service = model::service(cx);
            if !written.learned.is_empty()
                && let Err(failure) = service.remember_tasks(written.learned)
            {
                tracing::warn!("cannot remember the tasks: {}", failure.message);
            }
            if let Err(failure) = service.clear_last_report(self.day) {
                self.fail(failure, cx);
            }
        }
        cx.notify();
    }
}
