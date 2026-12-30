//! The month on screen and the chosen day. Kept while the app runs.

use chrono::{Datelike as _, Local, Months, NaiveDate};
use gpui_kit::{Context, SharedString};
use logtime_core::calendar::{DaySummary, MonthSummary};

use crate::{model, runtime};

pub enum Load {
    Loading,
    Ready(MonthSummary),
    Failed(SharedString),
}

pub struct Calendar {
    /// The first day of the month on screen.
    pub month: NaiveDate,
    pub selected: NaiveDate,
    pub load: Load,
    /// Only the answer to the newest request is kept.
    request: u64,
    answered: u64,
}

pub fn today() -> NaiveDate {
    Local::now().date_naive()
}

fn first_of(date: NaiveDate) -> NaiveDate {
    date.with_day(1).expect("every month has a first day")
}

impl Calendar {
    pub fn new() -> Self {
        Self {
            month: first_of(today()),
            selected: today(),
            load: Load::Loading,
            request: 0,
            answered: 0,
        }
    }

    /// Nothing newer is on its way from Redmine.
    pub fn settled(&self) -> bool {
        self.answered == self.request
    }

    pub fn selected_day(&self) -> Option<&DaySummary> {
        match &self.load {
            Load::Ready(summary) => summary.days.iter().find(|d| d.date == self.selected),
            _ => None,
        }
    }

    /// Reloads whenever something reached Redmine.
    pub fn follow_writes(cx: &mut Context<Self>) {
        cx.observe_global::<model::Written>(|calendar, cx| calendar.reload(cx))
            .detach();
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.request += 1;
        let request = self.request;
        // A refresh of the month on screen keeps it; anything else shows loading.
        let same = matches!(&self.load, Load::Ready(s) if s.year == self.month.year() && s.month == self.month.month());
        if !same {
            self.load = Load::Loading;
        }
        cx.notify();
        let service = model::service(cx);
        let (year, month) = (self.month.year(), self.month.month());
        cx.spawn(async move |calendar, cx| {
            let answer = runtime::run(async move { service.month(year, month).await }).await;
            let _ = calendar.update(cx, |calendar, cx| {
                if calendar.request != request {
                    return;
                }
                calendar.answered = request;
                calendar.load = match answer {
                    Ok(summary) => Load::Ready(summary),
                    Err(failure) => Load::Failed(failure.message.into()),
                };
                cx.notify();
            });
        })
        .detach();
    }

    pub fn select(&mut self, date: NaiveDate, cx: &mut Context<Self>) {
        self.selected = date;
        if first_of(date) != self.month {
            self.month = first_of(date);
            self.reload(cx);
        }
        cx.notify();
    }

    /// Previous or next month; the chosen day goes to its first.
    pub fn shift(&mut self, months: i32, cx: &mut Context<Self>) {
        let step = Months::new(months.unsigned_abs());
        let next = if months < 0 {
            self.month.checked_sub_months(step)
        } else {
            self.month.checked_add_months(step)
        };
        if let Some(next) = next {
            self.select(next, cx);
        }
    }
}
