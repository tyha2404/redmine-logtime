//! What a run of the agent is doing: how long it has taken, its last steps, and a way to stop it.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::*;

use crate::model::report::Run;
use crate::motion::enter;

/// Steps shown; the older ones have scrolled away.
const SHOWN: usize = 6;

/// "45s", "2 phút 05s".
fn elapsed(seconds: u64) -> String {
    match seconds / 60 {
        0 => format!("{seconds}s"),
        minutes => format!("{minutes} phút {:02}s", seconds % 60),
    }
}

/// Elements are `{id}-running` and `{id}-cancel`.
pub fn ai_log(
    id: &'static str,
    run: &Run,
    log: &[SharedString],
    on_cancel: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> impl IntoElement {
    let text = format!("{}, {}", run.what, elapsed(run.since.elapsed().as_secs()));
    let steps = log.iter().skip(log.len().saturating_sub(SHOWN));
    let cancel = Button::new(SharedString::from(format!("{id}-cancel")))
        .small()
        .label("Huỷ")
        .on_click(on_cancel);
    let log = v_flex()
        .id(SharedString::from(format!("{id}-running")))
        .test_support()
        .aria_label(text.clone())
        .gap_1()
        .text_sm()
        .text_color(cx.theme().muted_foreground)
        .child(
            h_flex()
                .gap_2()
                .child(Spinner::new().small())
                .child(div().flex_1().min_w_0().child(text))
                .child(cancel),
        )
        .children(steps.map(|line| div().text_xs().truncate().child(line.clone())));
    enter(id, log)
}

#[cfg(test)]
mod tests {
    #[test]
    fn long_runs_count_minutes() {
        assert_eq!(super::elapsed(59), "59s");
        assert_eq!(super::elapsed(125), "2 phút 05s");
    }
}
