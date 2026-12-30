//! What the panel has open for a day: its report, or a form. Kept while the user looks elsewhere.

use chrono::NaiveDate;
use gpui_kit::*;
use logtime_core::calendar::DaySummary;
use logtime_service::draft::Entry;
use logtime_service::model::{Batch, OpPayload, OpStatus, WritePlan};
use logtime_service::words;
use redmine_client::TimeEntry;

use super::DayPanel;
use super::rename::{self, RenameForm};
use crate::add_entry::{EntryForm, Event};
use crate::leave_form::{self, LeaveForm};
use crate::model::kept::{Kept, KeptDay};
use crate::model::report::Report;
use crate::model::{self, Written};
use crate::report::ReportPage;
use crate::write_dialog;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Idle,
    Report,
    Add,
    Leave,
}

#[derive(Default)]
pub struct Forms {
    pub mode: Mode,
    pub report: Option<(Entity<Report>, Entity<ReportPage>)>,
    pub entry: Option<Entity<EntryForm>>,
    pub leave: Option<Entity<LeaveForm>>,
    /// What the last write from this day's panel did.
    pub said: Option<SharedString>,
    subs: Vec<Subscription>,
}

/// The panel of the open window.
struct Current(WeakEntity<DayPanel>);

impl Global for Current {}

impl DayPanel {
    /// Keeps what was typed while the window is closed.
    pub(super) fn keep(&mut self, cx: &mut App) {
        let kept = self.forms.iter().map(|(date, forms)| {
            let day = KeptDay {
                mode: forms.mode,
                report: forms.report.as_ref().map(|(model, _)| model.clone()),
                entry: forms.entry.as_ref().map(|f| {
                    let form = f.read(cx);
                    (form.free, form.entry.clone())
                }),
                leave: forms.leave.as_ref().map(|f| f.read(cx).typed(cx)),
            };
            (*date, day)
        });
        let kept = kept.collect();
        cx.global_mut::<Kept>().days = kept;
    }

    /// Puts back what `keep` kept, in boxes of this window.
    pub(super) fn restore(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let current = Current(cx.entity().downgrade());
        cx.set_global(current);
        for (date, kept) in std::mem::take(&mut cx.global_mut::<Kept>().days) {
            if let Some(model) = kept.report {
                let page = cx.new(|cx| ReportPage::new(model.clone(), window, cx));
                self.forms.entry(date).or_default().report = Some((model, page));
            }
            if let Some((free, entry)) = kept.entry {
                self.add_entry(date, free, entry, window, cx);
            }
            if let Some(typed) = kept.leave {
                self.add_leave(date, Some(typed), window, cx);
            }
            self.forms.entry(date).or_default().mode = kept.mode;
        }
    }

    /// Opens the report of the chosen day, unless the day is full. With `quick`, the day's
    /// messages in Google Chat are added to it and matched.
    pub fn report_day(&mut self, quick: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(day) = self.model.read(cx).selected_day() else {
            return;
        };
        let (date, hours) = (day.date, day.hours);
        if hours + 1e-6 >= model::service(cx).settings().hours_per_day {
            let said = format!("Ngày {} đã log đủ giờ.", date.format("%d/%m"));
            self.forms.entry(date).or_default().said = Some(said.into());
            return cx.notify();
        }
        self.open_report(date, window, cx);
        let page = self.forms.get(&date).and_then(|f| f.report.clone());
        if let Some((_, page)) = page {
            page.focus_handle(cx).focus(window, cx);
            if quick {
                page.update(cx, |page, cx| page.quick_from_chat(date, window, cx));
            }
        }
    }

    pub(super) fn open_report(
        &mut self,
        date: NaiveDate,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let forms = self.forms.entry(date).or_default();
        forms.mode = Mode::Report;
        forms.said = None;
        if let Some((model, _)) = &forms.report {
            model.update(cx, |m, cx| m.recheck(cx));
        } else {
            let model = cx.new(|cx| Report::new(Some(date), cx));
            let page = cx.new(|cx| ReportPage::new(model.clone(), window, cx));
            forms.report = Some((model, page));
        }
        cx.notify();
    }

    pub(super) fn open_entry(
        &mut self,
        day: &DaySummary,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let date = day.date;
        let settings = model::service(cx).settings();
        let free = (settings.hours_per_day - day.hours).max(0.0);
        let forms = self.forms.entry(date).or_default();
        forms.mode = Mode::Add;
        forms.said = None;
        if forms.entry.is_none() {
            self.add_entry(date, free, Entry::new(&settings, free), window, cx);
        }
        cx.notify();
    }

    fn add_entry(
        &mut self,
        date: NaiveDate,
        free: f64,
        entry: Entry,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let form = cx.new(|cx| EntryForm::new(date, free, entry, window, cx));
        let sub =
            cx.subscribe_in(
                &form,
                window,
                move |this, _, event: &Event, window, cx| match event {
                    Event::Submit(plan) => this.confirm(date, plan.clone(), window, cx),
                    Event::Cancel => this.drop_forms(date, cx),
                },
            );
        let forms = self.forms.entry(date).or_default();
        forms.entry = Some(form);
        forms.subs.push(sub);
    }

    pub(super) fn open_leave(
        &mut self,
        date: NaiveDate,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let forms = self.forms.entry(date).or_default();
        forms.mode = Mode::Leave;
        forms.said = None;
        if forms.leave.is_none() {
            self.add_leave(date, None, window, cx);
        }
        cx.notify();
    }

    fn add_leave(
        &mut self,
        date: NaiveDate,
        typed: Option<leave_form::Typed>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let book = self.leave.clone();
        let form = cx.new(|cx| LeaveForm::new(date, book, typed, window, cx));
        let sub = cx.subscribe_in(
            &form,
            window,
            move |this, _, event, window, cx| match event {
                leave_form::Event::Submit(plan) => this.confirm(date, plan.clone(), window, cx),
                leave_form::Event::Cancel => this.drop_forms(date, cx),
            },
        );
        let forms = self.forms.entry(date).or_default();
        forms.leave = Some(form);
        forms.subs.push(sub);
    }

    /// Closes the form of `date`, sent or cancelled: nothing of it is kept.
    fn drop_forms(&mut self, date: NaiveDate, cx: &mut Context<Self>) {
        if let Some(forms) = self.forms.get_mut(&date) {
            forms.mode = Mode::Idle;
            forms.entry = None;
            forms.leave = None;
            forms.subs.clear();
        }
        cx.notify();
    }

    pub(super) fn close_report(&mut self, date: NaiveDate, cx: &mut Context<Self>) {
        if let Some(forms) = self.forms.get_mut(&date) {
            forms.mode = Mode::Idle;
        }
        cx.notify();
    }

    /// Asks before writing `plan` of `date`.
    pub(super) fn confirm(
        &mut self,
        date: NaiveDate,
        plan: WritePlan,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The window may be closed, and opened again, before Redmine answers.
        let answered = move |batch: &Batch, cx: &mut App| {
            let panel = cx.global::<Current>().0.clone();
            if panel
                .update(cx, |panel, cx| panel.answered(date, batch, cx))
                .is_err()
            {
                cx.global_mut::<Kept>().answered(date, batch);
            }
        };
        write_dialog::ask(plan, answered, window, cx);
    }

    pub(super) fn open_rename(
        &mut self,
        entry: &TimeEntry,
        issue: u32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let date = entry.spent_on;
        let form = cx.new(|cx| RenameForm::new(entry, issue, window, cx));
        let sub = cx.subscribe_in(
            &form,
            window,
            move |this, _, event, window, cx| match event {
                rename::Event::Save(rename) => {
                    let plan = WritePlan {
                        renames: vec![rename.clone()],
                        ..Default::default()
                    };
                    this.confirm(date, plan, window, cx);
                }
                rename::Event::Cancel => {
                    this.renaming = None;
                    cx.notify();
                }
            },
        );
        self.renaming = Some((form, sub));
        cx.notify();
    }

    /// A form whose refused entry got through from the history has nothing left to send.
    pub(super) fn forget_written(&mut self, cx: &mut Context<Self>) {
        let Some(batch) = cx.global::<Written>().0.clone() else {
            return;
        };
        let done = batch.ops.iter().filter(|o| o.status == OpStatus::Done);
        let done: Vec<i64> = done.map(|o| o.id).collect();
        let sent = |forms: &Forms| {
            let form = forms.entry.as_ref().map(|form| form.read(cx));
            form.is_some_and(|f| f.entry.refused.iter().any(|id| done.contains(id)))
        };
        let dates: Vec<_> = self
            .forms
            .iter()
            .filter(|(_, f)| sent(f))
            .map(|(d, _)| *d)
            .collect();
        for date in dates {
            self.drop_forms(date, cx);
        }
    }

    fn answered(&mut self, date: NaiveDate, batch: &Batch, cx: &mut Context<Self>) {
        let main = || batch.ops.iter().filter(|o| words::is_main(o));
        let done = main().filter(|o| o.status == OpStatus::Done).count();
        let forms = self.forms.entry(date).or_default();
        if done == 0 {
            // Sending the form again replaces what Redmine refused.
            let failed = main().filter(|o| o.status == OpStatus::Failed);
            let refused = failed.map(|o| o.id).collect();
            if let Some(form) = &forms.entry {
                form.update(cx, |form, _| form.entry.refused = refused);
            }
            return;
        }
        let (verb, noun) = words::what(&batch.ops);
        forms.said = Some(format!("Đã {verb} {done} {noun} trên Redmine.").into());
        if batch
            .ops
            .iter()
            .any(|o| matches!(o.payload, OpPayload::RenameIssue(_)))
        {
            // A form open for new work has nothing to do with a rename.
            self.renaming = None;
            cx.notify();
        } else {
            self.drop_forms(date, cx);
        }
    }
}
