//! The hours of today and this week, read in the background: the tray shows them, and once a
//! workday a system notification says what is missing.

use std::time::Duration;

use chrono::{Local, NaiveDate};
use gpui_kit::*;
use logtime_core::reminder::{due, message, shortfall, status};

use crate::model::calendar::today;
use crate::{model, runtime, tray};

const LOOK_EVERY: Duration = Duration::from_secs(60);
/// The tray has no refresh of its own, so it is read again often: one small request.
const READ_EVERY: Duration = Duration::from_secs(5 * 60);

pub struct Reminder {
    /// The day last checked with success: once a day is enough.
    checked: Option<NaiveDate>,
    checking: bool,
    /// Only the answer to the newest reading is shown.
    request: u64,
}

struct Running(#[allow(dead_code)] Entity<Reminder>);

impl Global for Running {}

/// Starts it; it runs until the app quits.
pub fn start(cx: &mut App) {
    let reminder = cx.new(|cx| {
        cx.observe_global::<model::Written>(Reminder::read).detach();
        cx.observe_global::<model::SettingsSaved>(Reminder::read)
            .detach();
        every(LOOK_EVERY, Reminder::look, cx);
        every(READ_EVERY, Reminder::read, cx);
        let mut reminder = Reminder {
            checked: None,
            checking: false,
            request: 0,
        };
        reminder.read(cx);
        reminder
    });
    cx.set_global(Running(reminder));
}

fn every(
    pause: Duration,
    run: fn(&mut Reminder, &mut Context<Reminder>),
    cx: &mut Context<Reminder>,
) {
    cx.spawn(async move |this, cx| {
        loop {
            cx.background_executor().timer(pause).await;
            if this.update(cx, run).is_err() {
                return;
            }
        }
    })
    .detach();
}

impl Reminder {
    /// Reads the hours again for the tray.
    fn read(&mut self, cx: &mut Context<Self>) {
        self.request += 1;
        let request = self.request;
        let service = model::service(cx);
        if !service.is_configured() {
            return tray::show(None, cx);
        }
        let day = today();
        cx.spawn(async move |this, cx| {
            let asked = service.clone();
            let answer = runtime::run(async move { asked.week_hours(day).await }).await;
            let _ = this.update(cx, |this, cx| {
                if this.request != request {
                    return;
                }
                let line = match answer {
                    Ok(logged) => status(&service.settings(), day, &logged),
                    Err(_) => "Chưa đọc được giờ từ Redmine".into(),
                };
                tray::show(Some(&line), cx);
            });
        })
        .detach();
    }

    /// Reminds when it is time and something is missing.
    fn look(&mut self, cx: &mut Context<Self>) {
        let service = model::service(cx);
        let now = Local::now().naive_local();
        let wanted = due(&service.settings(), now, self.checked) && service.is_configured();
        if self.checking || !wanted {
            return;
        }
        self.checking = true;
        let day = now.date();
        cx.spawn(async move |this, cx| {
            let asked = service.clone();
            let answer = runtime::run(async move { asked.week_hours(day).await }).await;
            let _ = this.update(cx, |this, cx| {
                this.checking = false;
                // Offline: tried again the next minute.
                let Ok(logged) = answer else { return };
                this.checked = Some(day);
                let settings = service.settings();
                let (today, week) = shortfall(&settings, day, &logged);
                if let Some((title, body)) = message(&settings, today, week, false) {
                    cx.show_system_notification(SystemNotification {
                        tag: "reminder".into(),
                        title: title.into(),
                        body: body.into(),
                        actions: Vec::new(),
                    });
                }
            });
        })
        .detach();
    }
}
