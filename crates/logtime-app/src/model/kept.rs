//! What outlives the window: it is closed while the app waits for the reminder, and shows the same
//! things when it opens again.

use std::collections::HashMap;

use chrono::NaiveDate;
use gpui_kit::*;
use logtime_service::draft::Entry;
use logtime_service::model::{Batch, Op, OpPayload, OpStatus};
use logtime_service::words;

use super::batches::Batches;
use super::calendar::Calendar;
use super::leave::Leave;
use super::report::Report;
use super::session::Session;
use super::update::Updates;
use crate::day_panel::Mode;
use crate::leave_form;
use crate::workspace::Page;

/// A day's report and forms, without the boxes they were typed in.
#[derive(Clone, Default)]
pub struct KeptDay {
    pub mode: Mode,
    pub report: Option<Entity<Report>>,
    /// With the hours the day had left.
    pub entry: Option<(f64, Entry)>,
    pub leave: Option<leave_form::Typed>,
}

#[derive(Clone)]
pub struct Kept {
    pub page: Page,
    pub calendar: Entity<Calendar>,
    pub leave: Entity<Leave>,
    pub report: Entity<Report>,
    pub batches: Entity<Batches>,
    pub session: Entity<Session>,
    pub updates: Entity<Updates>,
    pub days: HashMap<NaiveDate, KeptDay>,
}

impl Global for Kept {}

impl Kept {
    /// A write from the forms of `date` was answered while no window was open.
    pub fn answered(&mut self, date: NaiveDate, batch: &Batch) {
        let Some(day) = self.days.get_mut(&date) else {
            return;
        };
        let main = || batch.ops.iter().filter(|o| words::is_main(o));
        let renames = |o: &Op| matches!(o.payload, OpPayload::RenameIssue(_));
        if main().all(|o| o.status != OpStatus::Done) {
            // Sending the form again replaces what Redmine refused.
            let failed = main().filter(|o| o.status == OpStatus::Failed);
            if let Some((_, entry)) = &mut day.entry {
                entry.refused = failed.map(|o| o.id).collect();
            }
        } else if !batch.ops.iter().any(renames) {
            day.mode = Mode::Idle;
            day.entry = None;
            day.leave = None;
        }
    }

    pub fn new(cx: &mut App) -> Self {
        Self {
            page: Page::Calendar,
            calendar: cx.new(|cx| {
                Calendar::follow_writes(cx);
                Calendar::new()
            }),
            leave: cx.new(Leave::new),
            report: cx.new(|cx| Report::new(None, cx)),
            batches: cx.new(Batches::new),
            session: cx.new(|_| Session::default()),
            updates: cx.new(|_| Updates::default()),
            days: HashMap::new(),
        }
    }
}
