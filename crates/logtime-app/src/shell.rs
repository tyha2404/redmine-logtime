//! The app around its window, which may be closed while the app waits for the reminder.

use gpui_kit::component::TitleBar;
use gpui_kit::*;
use logtime_config::{APP_ID, UiState};

use crate::workspace::Workspace;
use crate::{APP_NAME, leaving, model};

/// The open window's contents.
struct Main(WeakEntity<Workspace>);

impl Global for Main {}

pub fn set_main(workspace: WeakEntity<Workspace>, cx: &mut App) {
    cx.set_global(Main(workspace));
}

/// Says who the app is, and quits once the last window is gone, unless it stays for the reminder.
pub fn install(cx: &mut App) {
    cx.set_app_identity(APP_ID, APP_NAME);
    cx.on_system_notification_response(|_, cx| show(cx));
    cx.on_window_closed(|cx, _| {
        if cx.windows().is_empty() && !leaving::stays(cx) {
            leaving::exit(cx);
        }
    })
    .detach();
}

/// Brings the window to the front, or opens it again as it was.
pub fn show(cx: &mut App) {
    cx.activate(true);
    match cx.windows().first().copied() {
        Some(window) => {
            let _ = window.update(cx, |_, window, _| window.activate_window());
        }
        None => open_window(cx),
    }
}

/// Shows the window on today's report; with `quick`, fills it from Google Chat and matches it.
pub fn log_today(quick: bool, cx: &mut App) {
    show(cx);
    let Some(workspace) = cx.try_global::<Main>().map(|main| main.0.clone()) else {
        return;
    };
    let _ = workspace.update(cx, |workspace, cx| workspace.log_today(quick, cx));
}

fn open_window(cx: &mut App) {
    let ui = UiState::load(model::service(cx).paths());
    let (width, height) = ui.window.map_or((1280., 800.), |w| (w.width, w.height));
    let bounds = Bounds::centered(None, size(px(width), px(height)), cx);
    let window_bounds = if ui.window.is_some_and(|w| w.maximized) {
        WindowBounds::Maximized(bounds)
    } else {
        WindowBounds::Windowed(bounds)
    };
    let mut options = TitleBar::window_options();
    options.window_bounds = Some(window_bounds);
    options.window_min_size = Some(size(px(800.), px(500.)));
    options.app_id = Some(APP_ID.into());
    if let Some(titlebar) = options.titlebar.as_mut() {
        titlebar.title = Some(APP_NAME.into());
    }
    let opened = gpui_kit::open_window(options, cx, |window, cx| {
        #[cfg(target_os = "linux")]
        crate::x11_startup::finish_startup_notification(window);
        cx.new(|cx| Workspace::new(window, cx))
    });
    if let Err(e) = opened {
        tracing::error!("cannot open the window: {e}");
    }
}
