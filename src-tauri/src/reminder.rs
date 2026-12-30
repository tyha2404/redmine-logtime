//! End-of-day reminder: on workdays at the chosen time, a system
//! notification when today (or this week so far) is short of hours. The
//! app keeps running in the menu bar / tray for it; see `lib.rs`.

use std::time::Duration;

use chrono::{Local, NaiveDate};
use logtime_core::reminder::{due, message, shortfall, week_start};
use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;

use crate::commands::client_for;
use crate::state::AppState;

/// Reads this week's hours from Redmine and notifies when short.
pub async fn check(app: &AppHandle, always: bool) -> Result<(), String> {
    let state = app.state::<AppState>();
    let settings = state.settings();
    let today = Local::now().date_naive();
    let client = client_for(&state.credentials, &settings, None)?;
    let logged: Vec<(NaiveDate, f64)> = client
        .my_time_entries(week_start(today), today)
        .await
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|e| (e.spent_on, e.hours))
        .collect();
    let (day, week) = shortfall(&settings, today, &logged);
    log::info!("Nhắc giờ: hôm nay thiếu {day}h, tuần thiếu {week}h");
    if let Some((title, body)) = message(&settings, day, week, always) {
        app.notification()
            .builder()
            .title(title)
            .body(body)
            .show()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Checks once a minute whether today's reminder is due.
pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut last: Option<NaiveDate> = None;
        loop {
            tokio::time::sleep(Duration::from_secs(60)).await;
            let settings = app.state::<AppState>().settings();
            let now = Local::now().naive_local();
            if !due(&settings, now, last) {
                continue;
            }
            match check(&app, false).await {
                Ok(()) => last = Some(now.date()),
                // Offline or no key yet: try again next minute, quietly.
                Err(e) => log::warn!("Nhắc giờ chưa kiểm tra được: {e}"),
            }
        }
    });
}
