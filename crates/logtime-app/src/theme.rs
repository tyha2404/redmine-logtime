//! The app's black and gold colors (`assets/theme.json`), and the day statuses it adds.

use std::rc::Rc;

use gpui_kit::component::{ActiveTheme as _, Theme, ThemeConfig, ThemeMode, ThemeSet};
use gpui_kit::{App, Hsla, rgb};

/// A colour of the theme.
pub type Color = Hsla;

const FILE: &str = include_str!("../assets/theme.json");
const NAME: &str = "Redmine Logtime";

/// Replace the component library's themes with ours. True when they were not in place yet, so the
/// current mode has to be loaded again.
pub fn install(cx: &mut App) -> bool {
    if Theme::global(cx).dark_theme.name.starts_with(NAME) {
        return false;
    }
    let set: ThemeSet = serde_json::from_str(FILE).expect("assets/theme.json is valid");
    let of = |mode: ThemeMode| -> Rc<ThemeConfig> {
        let theme = set.themes.iter().find(|t| t.mode == mode);
        Rc::new(theme.expect("a theme for each mode").clone())
    };
    let (light, dark) = (of(ThemeMode::Light), of(ThemeMode::Dark));
    Theme::update(cx, |theme| {
        theme.light_theme = light;
        theme.dark_theme = dark;
        // No outline around a focused control: its own border turns stronger.
        theme.focus_ring = false;
    });
    true
}

/// How a day reads on the calendar. A color always comes with hours or words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Full,
    Partial,
    Missing,
    Over,
    Leave,
    Off,
}

impl Status {
    /// For the contrast test, which walks every status.
    #[cfg(test)]
    pub const ALL: [Self; 6] = [
        Self::Full,
        Self::Partial,
        Self::Missing,
        Self::Over,
        Self::Leave,
        Self::Off,
    ];

    #[cfg(test)]
    pub fn name(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Partial => "partial",
            Self::Missing => "missing",
            Self::Over => "over",
            Self::Leave => "leave",
            Self::Off => "off",
        }
    }

    /// Under the hours logged that day; the text of the status stays readable on it.
    pub fn fill(self, cx: &App) -> Hsla {
        self.color(cx).opacity(0.18)
    }

    /// The status colors of the old app; the theme of the component library has no slot for some.
    pub fn color(self, cx: &App) -> Hsla {
        let theme = cx.theme();
        match self {
            Self::Full => theme.success,
            // Orange, not gold: gold means "chosen".
            Self::Partial => theme.warning,
            Self::Missing => theme.danger,
            Self::Over => rgb(0x7db4ff).into(),
            Self::Leave => rgb(0xc9a2f2).into(),
            Self::Off => theme.muted_foreground,
        }
    }
}
