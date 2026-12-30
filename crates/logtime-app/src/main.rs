//! Redmine Logtime desktop application.

mod add_entry;
mod ai_log;
mod assets;
#[cfg(test)]
mod background_ui_tests;
mod calendar;
#[cfg(test)]
mod calendar_ui_tests;
mod contrast;
mod date_range;
mod day_panel;
#[cfg(target_os = "macos")]
mod dock_quit;
#[cfg(test)]
mod entry_ui_tests;
mod field_form;
#[cfg(test)]
mod fill_ui_tests;
mod fmt;
mod gchat_dialog;
#[cfg(test)]
mod gchat_ui_tests;
mod history;
#[cfg(test)]
mod history_ui_tests;
mod issue_picker;
#[cfg(test)]
mod keys_ui_tests;
#[cfg(test)]
mod layout_ui_tests;
mod leave;
mod leave_form;
#[cfg(test)]
mod leave_ui_tests;
mod leaving;
#[cfg(unix)]
mod linux_session;
mod menus;
mod model;
mod motion;
#[cfg(test)]
mod motion_ui_tests;
mod palette;
#[cfg(test)]
mod recheck_ui_tests;
mod recurring_fill;
#[cfg(test)]
mod rename_ui_tests;
mod report;
#[cfg(test)]
mod report_ui_tests;
#[cfg(test)]
mod result_ui_tests;
mod runtime;
mod settings;
#[cfg(test)]
mod settings_ui_tests;
mod setup;
#[cfg(test)]
mod setup_ui_tests;
mod shell;
#[cfg(test)]
mod states_ui_tests;
#[cfg(test)]
mod test_support;
mod theme;
mod tray;
mod update_dialog;
#[cfg(test)]
mod update_ui_tests;
mod widgets;
mod workspace;
mod write_dialog;
#[cfg(test)]
mod write_ui_tests;
#[cfg(target_os = "linux")]
mod x11_startup;

use std::sync::Arc;

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::*;
use logtime_config::Paths;
use logtime_service::Service;

pub(crate) const APP_NAME: &str = "Redmine Logtime";
pub(crate) const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

gpui_kit::actions!(
    redmine_logtime,
    [
        CloseWindow,
        Quit,
        HideApp,
        HideOthers,
        OpenPalette,
        PreviousMonth,
        NextMonth,
        GoToday,
        AnalyzeReport,
        QuickMatch,
        SaveSettings,
        GoCalendar,
        GoReport,
        GoLeave,
        GoHistory,
        OpenSettings,
        OpenLeaveSettings
    ]
);

/// Shared by `main` and the UI tests.
pub(crate) fn init_ui(cx: &mut App) {
    gpui_kit::init(cx);
    assets::load_fonts(cx);
    // The app is always dark.
    if theme::install(cx) {
        Theme::change(ThemeMode::Dark, None, cx);
    }
    cx.bind_keys(menus::key_bindings());
    cx.on_action(|_: &Quit, cx| leaving::quit(cx));
    menus::install(cx);
}

fn main() {
    #[cfg(target_os = "linux")]
    linux_session::ensure_wayland_display();
    let Some(paths) = Paths::resolve() else {
        eprintln!("{APP_NAME}: không tìm được thư mục người dùng.");
        std::process::exit(1);
    };
    if let Err(e) = logtime_config::log::init(&paths) {
        eprintln!("{APP_NAME}: không mở được file log: {e}");
    }
    tracing::info!("{APP_NAME} {APP_VERSION} khởi động");
    let service = match Service::open(paths) {
        Ok(service) => Arc::new(service),
        Err(failure) => {
            eprintln!("{APP_NAME}: {}", failure.message);
            std::process::exit(1);
        }
    };
    // The login item starts it without a window.
    let hidden = std::env::args().any(|arg| arg == logtime_service::HIDDEN);
    let app = gpui_kit::application()
        .with_assets(assets::AppAssets)
        .with_quit_mode(QuitMode::Explicit);
    // The Dock icon.
    app.on_reopen(shell::show);
    app.run(move |cx| {
        init_ui(cx);
        model::install(service, cx);
        shell::install(cx);
        #[cfg(target_os = "macos")]
        dock_quit::install(cx);
        tray::install(tray::system, cx);
        model::reminder::start(cx);
        model::update::start(cx);
        // Without a tray there would be no way to the window.
        if !hidden || !tray::exists(cx) {
            shell::show(cx);
        }
    });
}
