//! WCAG contrast, to keep every pair of text and ground readable.

use gpui_kit::{Hsla, Rgba};

#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn contrast(a: Hsla, b: Hsla) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// WCAG relative luminance.
fn luminance(color: Hsla) -> f32 {
    let c = Rgba::from(color);
    let linear = |v: f32| {
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b)
}

#[cfg(test)]
mod tests {
    use gpui_kit::TestAppContext;
    use gpui_kit::component::{ActiveTheme as _, Theme, ThemeMode};

    use super::contrast;
    use crate::theme;

    #[gpui_kit::test]
    fn text_is_readable(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        cx.update(|cx| {
            assert!(theme::install(cx));
            assert!(!theme::install(cx), "only once");
            Theme::change(ThemeMode::Dark, None, cx);
            let t = cx.theme();
            let mut pairs = vec![
                ("text", t.foreground, t.background),
                ("muted text", t.muted_foreground, t.background),
                ("muted text on a panel", t.muted_foreground, t.muted),
                ("primary button", t.primary_foreground, t.primary),
                ("primary as text", t.primary, t.background),
                ("link", t.link, t.background),
                ("popover", t.popover_foreground, t.popover),
                ("activity bar", t.sidebar_foreground, t.sidebar),
                ("danger", t.danger_foreground, t.danger),
                ("warning", t.warning_foreground, t.warning),
                ("success", t.success_foreground, t.success),
            ];
            // Each day status is written on the window and on a panel.
            for status in theme::Status::ALL {
                pairs.push((status.name(), status.color(cx), t.background));
                pairs.push((status.name(), status.color(cx), t.popover));
                // The day's number and hours stand on the fill of its cell.
                let filled = t.background.blend(status.fill(cx));
                pairs.push((status.name(), status.color(cx), filled));
                pairs.push(("number of a filled day", t.foreground, filled));
                pairs.push(("number of today, filled", t.primary, filled));
            }
            for (name, text, ground) in pairs {
                let ratio = contrast(text, ground);
                assert!(ratio >= 4.5, "{name}: {ratio}");
            }
            // Borders of inputs and the focus ring.
            for (name, line) in [("input border", t.input), ("focus ring", t.ring)] {
                let ratio = contrast(line, t.background);
                assert!(ratio >= 3.0, "{name}: {ratio}");
            }
        });
    }
}
