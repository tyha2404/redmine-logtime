//! The menu bar / tray icon: today's hours, and shortcuts into the window. It never writes.

use gpui_kit::{App, Global};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

use crate::{APP_NAME, leaving, shell};

/// What the user picked in the icon's menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    LogToday,
    QuickMatch,
    Open,
    Quit,
}

/// Every pick with its text, in the order of the menu.
pub const ITEMS: [(Pick, &str); 4] = [
    (Pick::LogToday, "Ghi logtime hôm nay…"),
    (Pick::QuickMatch, "Khớp nhanh từ Google Chat"),
    (Pick::Open, "Mở Redmine Logtime"),
    (Pick::Quit, "Thoát"),
];

/// The icon on this machine; tests stand in their own.
pub trait Tray {
    /// Puts today's hours on top of the menu, or nothing while they are unknown.
    fn show(&self, status: Option<&str>);
}

struct Installed(Option<Box<dyn Tray>>);

impl Global for Installed {}

/// Puts up the icon `make` builds. Without one the app still runs, and closing its window quits.
#[allow(clippy::type_complexity)]
pub fn install(
    make: impl FnOnce(UnboundedSender<Pick>) -> Result<Box<dyn Tray>, String>,
    cx: &mut App,
) {
    let (sender, mut picks) = unbounded_channel();
    let tray = make(sender)
        .inspect_err(|e| tracing::warn!("no tray icon: {e}"))
        .ok();
    cx.set_global(Installed(tray));
    cx.spawn(async move |cx| {
        while let Some(pick) = picks.recv().await {
            cx.update(|cx| match pick {
                Pick::Open => shell::show(cx),
                Pick::Quit => leaving::quit(cx),
                Pick::LogToday => shell::log_today(false, cx),
                Pick::QuickMatch => shell::log_today(true, cx),
            });
        }
    })
    .detach();
}

pub fn exists(cx: &App) -> bool {
    cx.try_global::<Installed>().is_some_and(|t| t.0.is_some())
}

pub fn show(status: Option<&str>, cx: &App) {
    if let Some(Installed(Some(tray))) = cx.try_global::<Installed>() {
        tray.show(status);
    }
}

pub use system::system;

mod system {
    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

    use super::*;

    struct SystemTray(TrayIcon);

    /// The real icon. Call it on the main thread, once the app runs.
    pub fn system(picks: UnboundedSender<Pick>) -> Result<Box<dyn Tray>, String> {
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            let picked = ITEMS.iter().find(|(pick, _)| event.id == id(*pick));
            if let Some((pick, _)) = picked {
                let _ = picks.send(*pick);
            }
        }));
        // macOS recolours a one-colour template with its menu bar; other bars get the logo.
        let template = cfg!(target_os = "macos");
        let png: &[u8] = match template {
            true => include_bytes!("../assets/tray/template.png"),
            false => include_bytes!("../assets/tray/color.png"),
        };
        let picture = image::load_from_memory_with_format(png, image::ImageFormat::Png);
        let picture = picture.map_err(|e| e.to_string())?.into_rgba8();
        let (width, height) = picture.dimensions();
        let icon = Icon::from_rgba(picture.into_raw(), width, height).map_err(|e| e.to_string())?;
        let tray = TrayIconBuilder::new()
            .with_tooltip(APP_NAME)
            .with_icon(icon)
            .with_icon_as_template(template)
            .with_menu(Box::new(menu(None).map_err(|e| e.to_string())?))
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Box::new(SystemTray(tray)))
    }

    fn id(pick: Pick) -> String {
        format!("{pick:?}")
    }

    fn menu(status: Option<&str>) -> Result<Menu, tray_icon::menu::Error> {
        let menu = Menu::new();
        if let Some(line) = status {
            menu.append(&MenuItem::new(line, false, None))?;
            menu.append(&PredefinedMenuItem::separator())?;
        }
        for (pick, text) in ITEMS {
            if pick == Pick::Open {
                menu.append(&PredefinedMenuItem::separator())?;
            }
            menu.append(&MenuItem::with_id(id(pick), text, true, None))?;
        }
        Ok(menu)
    }

    impl Tray for SystemTray {
        fn show(&self, status: Option<&str>) {
            match menu(status) {
                Ok(menu) => self.0.set_menu(Some(Box::new(menu))),
                Err(e) => tracing::warn!("cannot change the tray menu: {e}"),
            }
            let tooltip = match status {
                Some(status) => format!("{APP_NAME} · {status}"),
                None => APP_NAME.into(),
            };
            if let Err(e) = self.0.set_tooltip(Some(tooltip)) {
                tracing::warn!("cannot change the tray tooltip: {e}");
            }
        }
    }
}
