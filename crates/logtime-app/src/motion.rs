//! Small, shared motions. Durations live here so the app moves at one pace. Animations finish at
//! once when the system asks for less motion: gpui-kit reads that setting when it starts.

use std::time::Duration;

use gpui_kit::base::motion::{Transition, transition};
use gpui_kit::component::animation::ease_out_cubic;
use gpui_kit::*;

/// Something that appears: a page, a note, a form.
const ENTER: Duration = Duration::from_millis(180);
/// A bar or a cell on its way to its level.
const GROW: Duration = Duration::from_millis(240);
/// Between one day of the month and the next.
const DAY_STEP: Duration = Duration::from_millis(10);
/// One breath of a skeleton, which goes on as long as the wait.
const BREATH: Duration = Duration::from_millis(1300);

/// Fades `el` in when `key` is first drawn; while it stays on screen the same `key` never replays.
pub fn enter<E>(key: impl Into<ElementId>, el: E) -> AnyElement
where
    E: IntoElement + Styled + 'static,
{
    let key = ElementId::NamedChild(key.into().into(), "enter".into());
    let animation = Animation::new(ENTER).with_easing(ease_out_cubic);
    el.with_animation(key, animation, |el, t| el.opacity(t))
        .into_any_element()
}

/// Something that stands for what is loading, breathing slowly.
pub fn breathe<E>(key: impl Into<ElementId>, el: E) -> AnyElement
where
    E: IntoElement + Styled + 'static,
{
    let animation = Animation::new(BREATH)
        .repeat_synced()
        .with_easing(bounce(ease_in_out))
        .with_max_fps(30.);
    el.with_animation(key, animation, |el, t| el.opacity(1. - 0.5 * t))
        .into_any_element()
}

/// A part of a whole, such as the length of a bar: it starts at nothing, then follows `share`.
#[derive(IntoElement)]
pub struct Grow {
    id: ElementId,
    share: f32,
    delay: Duration,
    shape: Box<dyn FnOnce(f32) -> AnyElement>,
}

pub fn grow(
    id: impl Into<ElementId>,
    share: f32,
    shape: impl FnOnce(f32) -> AnyElement + 'static,
) -> Grow {
    Grow {
        id: id.into(),
        share,
        delay: Duration::ZERO,
        shape: Box::new(shape),
    }
}

impl Grow {
    /// The `n`th of a month's days: they start one after another.
    pub fn nth_day(mut self, n: u32) -> Self {
        self.delay = DAY_STEP * n;
        self
    }
}

impl RenderOnce for Grow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let name = |part: &'static str| ElementId::NamedChild(self.id.clone().into(), part.into());
        // A transition starts from the first value it is given.
        let drawn = window.use_keyed_state(name("drawn"), cx, |_, _| false);
        let first = !*drawn.read(cx);
        if first {
            drawn.update(cx, |drawn, _| *drawn = true);
            window.request_animation_frame();
        }
        let target = if first && !cx.reduce_motion() {
            0.
        } else {
            self.share
        };
        let policy = Transition::new(GROW).delay(self.delay);
        let share = transition(name("share"), target, policy, window, cx);
        (self.shape)(share)
    }
}
