//! Menu bar / tray icon: today's hours at a glance, and shortcuts that open
//! the window where the user reviews and confirms. The tray itself never
//! writes to Redmine.

use std::sync::OnceLock;
use std::time::Duration;

use chrono::{Local, NaiveDate};
use logtime_core::reminder::{status, week_start};
use tauri::async_runtime::Mutex;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, Wry};

use crate::commands::client_for;
use crate::state::AppState;

const ID: &str = "main";
/// Sent to the window with the action's id; `App.tsx` opens the page.
const EVENT: &str = "tray-action";
/// No manual refresh in the menu, so re-read often (one small request).
const REFRESH_EVERY: Duration = Duration::from_secs(5 * 60);

/// Shortcuts into the app, handled by the window (see `App.tsx`).
const ACTIONS: [(&str, &str); 2] = [
    ("today", "Ghi logtime hôm nay…"),
    ("quick", "Khớp nhanh từ Google Chat"),
];

pub fn exists(app: &AppHandle) -> bool {
    app.tray_by_id(ID).is_some()
}

/// Builds the tray, then keeps its hours fresh.
pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let mut builder = TrayIconBuilder::with_id(ID)
        .tooltip("Redmine Logtime")
        .menu(&menu(app, None)?)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => crate::show_main(app),
            "quit" => app.exit(0),
            id if ACTIONS.iter().any(|(a, _)| *a == id) => {
                crate::show_main(app);
                let _ = app.emit_to("main", EVENT, id);
            }
            _ => {}
        });
    // macOS: a one-colour template icon that follows the menu bar's light or
    // dark look. Elsewhere the coloured app icon (Ubuntu's top bar is dark).
    #[cfg(target_os = "macos")]
    {
        let glyph = tauri::image::Image::from_bytes(include_bytes!("../icons/tray-template.png"))?;
        builder = builder.icon(glyph).icon_as_template(true);
    }
    #[cfg(not(target_os = "macos"))]
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;

    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            refresh(&app).await;
            tokio::time::sleep(REFRESH_EVERY).await;
        }
    });
    Ok(())
}

/// Re-reads the hours in the background, e.g. after a write or undo.
pub fn refresh_soon(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move { refresh(&app).await });
}

async fn refresh(app: &AppHandle) {
    let Some(tray) = app.tray_by_id(ID) else {
        return;
    };
    // One at a time, so a slow older read never overwrites a newer one.
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    let _turn = LOCK.get_or_init(|| Mutex::new(())).lock().await;

    let status = match read(app).await {
        Ok(s) => s,
        Err(e) => {
            log::warn!("Thanh menu chưa đọc được giờ: {e}");
            e.into_status()
        }
    };
    let tooltip = match &status {
        Some(s) => format!("Redmine Logtime · {s}"),
        None => "Redmine Logtime".into(),
    };
    let result = menu(app, status.as_deref()).and_then(|m| {
        tray.set_menu(Some(m))?;
        tray.set_tooltip(Some(tooltip))
    });
    if let Err(e) = result {
        log::warn!("Không cập nhật được thanh menu: {e}");
    }
}

enum ReadError {
    /// No URL or key yet: show no hours at all.
    NotSetUp,
    Redmine(String),
}

impl ReadError {
    fn into_status(self) -> Option<String> {
        match self {
            Self::NotSetUp => None,
            Self::Redmine(_) => Some("Chưa đọc được giờ từ Redmine".into()),
        }
    }
}

impl std::fmt::Display for ReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotSetUp => f.write_str("chưa cấu hình Redmine"),
            Self::Redmine(e) => f.write_str(e),
        }
    }
}

async fn read(app: &AppHandle) -> Result<Option<String>, ReadError> {
    let state = app.state::<AppState>();
    let settings = state.settings();
    let client =
        client_for(&state.credentials, &settings, None).map_err(|_| ReadError::NotSetUp)?;
    let today = Local::now().date_naive();
    let logged: Vec<(NaiveDate, f64)> = client
        .my_time_entries(week_start(today), today)
        .await
        .map_err(|e| ReadError::Redmine(e.to_string()))?
        .into_iter()
        .map(|e| (e.spent_on, e.hours))
        .collect();
    Ok(Some(status(&settings, today, &logged)))
}

fn menu(app: &AppHandle, status: Option<&str>) -> tauri::Result<Menu<Wry>> {
    let menu = Menu::new(app)?;
    if let Some(line) = status {
        menu.append(&MenuItem::new(app, line, false, None::<&str>)?)?;
        menu.append(&PredefinedMenuItem::separator(app)?)?;
    }
    let item = |id: &str, text: &str| MenuItem::with_id(app, id, text, true, None::<&str>);
    for (id, text) in ACTIONS {
        menu.append(&item(id, text)?)?;
    }
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&item("open", "Mở Redmine Logtime")?)?;
    menu.append(&item("quit", "Thoát")?)?;
    Ok(menu)
}
