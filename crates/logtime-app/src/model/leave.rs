//! The leave of each year, read once and shared by the page and the forms.

use std::collections::HashMap;

use gpui_kit::*;
use redmine_client::TimeEntry;

use crate::{model, runtime};

#[derive(Default)]
pub struct Year {
    /// None until they are read.
    pub entries: Option<Vec<TimeEntry>>,
    pub error: Option<SharedString>,
    pub loading: bool,
    /// Only the answer to the newest question is kept.
    asked: u64,
}

#[derive(Default)]
pub struct Leave {
    years: HashMap<i32, Year>,
}

impl Leave {
    pub fn new(cx: &mut Context<Self>) -> Self {
        // A write or new settings: what was read is out of date. It stays until the new answer.
        cx.observe_global::<model::Written>(Self::reload_all)
            .detach();
        cx.observe_global::<model::SettingsSaved>(Self::reload_all)
            .detach();
        Self::default()
    }

    fn reload_all(&mut self, cx: &mut Context<Self>) {
        for year in self.years.keys().copied().collect::<Vec<_>>() {
            self.reload(year, cx);
        }
    }

    pub fn year(&self, year: i32) -> Option<&Year> {
        self.years.get(&year)
    }

    /// Reads `year` unless it is there already.
    pub fn need(&mut self, year: i32, cx: &mut Context<Self>) {
        if !self.years.contains_key(&year) {
            self.reload(year, cx);
        }
    }

    pub fn reload(&mut self, year: i32, cx: &mut Context<Self>) {
        let service = model::service(cx);
        if !service.is_configured() || service.settings().leave_types.is_empty() {
            self.years.remove(&year);
            return cx.notify();
        }
        let known = self.years.entry(year).or_default();
        known.asked += 1;
        let asked = known.asked;
        known.loading = true;
        known.error = None;
        cx.notify();
        cx.spawn(async move |leave, cx| {
            let answer = runtime::run(async move { service.leave_entries(year).await }).await;
            let _ = leave.update(cx, |leave, cx| {
                let known = leave.years.get_mut(&year).filter(|y| y.asked == asked);
                let Some(known) = known else {
                    return;
                };
                known.loading = false;
                match answer {
                    Ok(entries) => known.entries = Some(entries),
                    Err(failure) => {
                        known.entries = None;
                        known.error = Some(failure.message.into());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}
