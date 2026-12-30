//! Hours logged elsewhere since the analysis: read again when the result opens and before a write.

use chrono::Local;
use gpui_kit::*;
use logtime_service::Failure;

use super::report::Report;
use crate::{model, runtime};

/// Whether the figures of the result are those of Redmine.
#[derive(Default)]
pub struct Freshness {
    /// The answers of earlier questions no longer count.
    asked: usize,
    pub reading: bool,
    /// The last try failed: the hours may be out of date.
    pub stale: bool,
    /// The hours to write changed because of what was found.
    pub changed: bool,
}

impl Freshness {
    /// Another analysis, or none: what was asked for the last one is void.
    pub fn reset(&mut self) {
        *self = Self {
            asked: self.asked + 1,
            ..Self::default()
        };
    }
}

impl Report {
    /// Reads Redmine's hours again for the result on screen.
    pub fn recheck(&mut self, cx: &mut Context<Self>) {
        // A write on its way asks for itself.
        if self.preparing {
            return;
        }
        self.read_hours(cx, |report, answer, cx| {
            if let Err(failure) = answer {
                tracing::warn!("cannot read the hours again: {}", failure.message);
                report.fresh.stale = true;
            }
            cx.notify();
        });
    }

    /// `then` learns whether a write would now send something else.
    pub(super) fn read_hours(
        &mut self,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, Result<bool, Failure>, &mut Context<Self>) + 'static,
    ) {
        let Some(view) = self.draft.view().filter(|_| !self.running()).cloned() else {
            return;
        };
        self.fresh.asked += 1;
        self.fresh.reading = true;
        cx.notify();
        let asked = self.fresh.asked;
        let service = model::service(cx);
        cx.spawn(async move |report, cx| {
            let answer = runtime::run(async move { service.logged_since(&view).await }).await;
            let _ = report.update(cx, |report, cx| {
                if report.fresh.asked != asked {
                    return;
                }
                report.fresh.reading = false;
                let changed = answer.map(|entries| {
                    let settings = model::service(cx).settings();
                    let today = Local::now().date_naive();
                    let mut changed = false;
                    report.edit(
                        |draft| changed = draft.recheck(&entries, &settings, today),
                        cx,
                    );
                    report.fresh.stale = false;
                    report.fresh.changed |= changed;
                    changed
                });
                then(report, changed, cx);
            });
        })
        .detach();
    }
}
