//! Fonts, and the codicons the app uses (CC BY 4.0, © Microsoft) next to the library's own icons.

use std::borrow::Cow;

use gpui_kit::{App, AssetSource, Result, SharedString};

pub fn load_fonts(cx: &mut App) {
    let fonts: Vec<Cow<'static, [u8]>> = vec![
        Cow::Borrowed(include_bytes!("../assets/fonts/Archivo-Regular.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/Archivo-SemiBold.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/Archivo-Bold.ttf")),
    ];
    if let Err(e) = cx.text_system().add_fonts(fonts) {
        tracing::warn!("cannot load the bundled font: {e}");
    }
}

macro_rules! codicons {
    ($($name:literal),* $(,)?) => {
        &[$((concat!("codicons/", $name, ".svg"), include_bytes!(concat!("../assets/icons/", $name, ".svg")))),*]
    };
}

const CODICONS: &[(&str, &[u8])] = codicons![
    "add",
    "calendar",
    "check",
    "checklist",
    "chevron-down",
    "chevron-left",
    "chevron-right",
    "close",
    "cloud-download",
    "coffee",
    "edit",
    "file-text",
    "history",
    "menu",
    "refresh",
    "server",
    "settings-gear",
    "sync",
    "warning",
];

/// The app's icons first, then `gpui-kit`'s component assets.
pub struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match CODICONS.iter().find(|(name, _)| *name == path) {
            Some((_, bytes)) => Ok(Some(Cow::Borrowed(*bytes))),
            None => gpui_kit::assets::Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        gpui_kit::assets::Assets.list(path)
    }
}
