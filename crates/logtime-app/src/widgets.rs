//! Small pieces every page shares.

use std::rc::Rc;

use gpui_kit::base::{Disableable as _, TestSupportExt as _};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::popover::Popover;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, Selectable as _, Sizable as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::motion::{breathe, enter, grow};

/// What a line of text is for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Plain,
    Muted,
    Good,
    Warn,
    Bad,
}

impl Tone {
    pub fn color(self, cx: &App) -> crate::theme::Color {
        let theme = cx.theme();
        match self {
            Self::Plain => theme.foreground,
            Self::Muted => theme.muted_foreground,
            Self::Good => theme.success,
            Self::Warn => theme.warning,
            Self::Bad => theme.danger,
        }
    }
}

/// A line that says something, readable by tests and screen readers.
pub fn note(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    tone: Tone,
    cx: &App,
) -> AnyElement {
    let (id, text) = (id.into(), text.into());
    let line = div()
        .id(id.clone())
        .test_support()
        .aria_label(text.clone())
        .min_w_0()
        .text_sm()
        .text_color(tone.color(cx))
        .child(text);
    enter(id, line)
}

/// The one box of the app: a group on the window's ground.
pub fn card(cx: &App) -> Div {
    let theme = cx.theme();
    v_flex()
        .flex_shrink_0()
        .p_3()
        .gap_2()
        .rounded(theme.radius_lg)
        .bg(theme.group_box)
        .border_1()
        .border_color(theme.border)
}

/// The heading of a page.
pub fn page_title(title: impl Into<SharedString>) -> impl IntoElement {
    div()
        .flex_shrink_0()
        .text_2xl()
        .font_weight(FontWeight::BOLD)
        .child(title.into())
}

/// A heading inside a page.
pub fn section(title: impl Into<SharedString>) -> impl IntoElement {
    div()
        .flex_shrink_0()
        .text_sm()
        .font_weight(FontWeight::SEMIBOLD)
        .child(title.into())
}

/// A labelled form row.
pub fn field(label: impl Into<SharedString>, control: impl IntoElement, cx: &App) -> Div {
    let label = div()
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .child(label.into());
    v_flex().min_w_0().gap_1().child(label).child(control)
}

/// An icon-only button; `label` is its tooltip and its name.
pub fn icon_button(
    id: impl Into<ElementId>,
    icon: &'static str,
    label: impl Into<SharedString>,
) -> Button {
    let label = label.into();
    Button::new(id)
        .icon(Icon::default().path(icon))
        .ghost()
        .small()
        .accessibility_label(label.clone())
        .tooltip(label)
}

/// A few skeleton rows while something loads.
pub fn skeleton(id: &'static str, rows: usize, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let bars = (0..rows).map(|_| {
        div()
            .h(px(20.))
            .w_full()
            .rounded(theme.radius)
            .bg(theme.skeleton)
    });
    let bars = v_flex().id(id).test_support().gap_2().children(bars);
    breathe((id, 0usize), bars)
}

type OnPick = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// A select: `options` in a list under the button. Its options are `{id}-{index}`.
#[derive(IntoElement)]
pub struct Choice {
    id: SharedString,
    options: Vec<SharedString>,
    chosen: Option<usize>,
    empty: SharedString,
    disabled: bool,
    on_pick: OnPick,
}

impl Choice {
    pub fn new(
        id: impl Into<SharedString>,
        options: impl IntoIterator<Item = impl Into<SharedString>>,
        chosen: Option<usize>,
        on_pick: impl Fn(usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            options: options.into_iter().map(Into::into).collect(),
            chosen,
            empty: "Chọn…".into(),
            disabled: false,
            on_pick: Rc::new(on_pick),
        }
    }

    /// What the button says while nothing is chosen.
    pub fn empty(mut self, text: impl Into<SharedString>) -> Self {
        self.empty = text.into();
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for Choice {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let shown = self.chosen.and_then(|n| self.options.get(n)).cloned();
        let label = shown.unwrap_or(self.empty);
        let trigger = Button::new(self.id.clone())
            .small()
            .w_full()
            .accessibility_label(label.clone())
            .disabled(self.disabled)
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_2()
                    .child(div().flex_1().min_w_0().truncate().child(label))
                    .child(Icon::new(IconName::ChevronDown).xsmall()),
            );
        let (id, options, chosen, on_pick) = (self.id, self.options, self.chosen, self.on_pick);
        Popover::new(SharedString::from(format!("{id}-list")))
            .p_1()
            .trigger(trigger)
            .content(move |_, _, cx| {
                let rows = options.iter().enumerate().map(|(n, option)| {
                    let on_pick = on_pick.clone();
                    Button::new(SharedString::from(format!("{id}-{n}")))
                        .ghost()
                        .small()
                        .selected(chosen == Some(n))
                        .accessibility_label(option.clone())
                        .child(div().flex_1().child(option.clone()))
                        .on_click(cx.listener(move |list, _, window, cx| {
                            on_pick(n, window, cx);
                            list.dismiss(window, cx);
                        }))
                });
                v_flex()
                    .min_w(px(160.))
                    .max_h(px(280.))
                    .overflow_y_scrollbar()
                    .children(rows)
            })
    }
}

/// Two or more ways to fill in the same form.
pub fn tabs(
    items: &[(&'static str, &'static str)],
    chosen: usize,
    on_pick: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let on_pick: OnPick = Rc::new(on_pick);
    let buttons = items.iter().enumerate().map(|(n, (id, label))| {
        let on_pick = on_pick.clone();
        Button::new(*id)
            .ghost()
            .small()
            .label(*label)
            .selected(n == chosen)
            .toggled(n == chosen)
            .on_click(move |_, window, cx| on_pick(n, window, cx))
    });
    h_flex().flex_wrap().gap_1().children(buttons)
}

/// A button that is on or off; gold marks the ones that are on.
pub fn toggle(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    on: bool,
    cx: &App,
) -> Button {
    let gold = cx.theme().primary;
    Button::new(id.into())
        .small()
        .label(label)
        .selected(on)
        .toggled(on)
        .when(on, |button| button.text_color(gold))
}

/// One of a few values; its buttons are `{id}-{index}`.
pub fn segmented(
    id: &'static str,
    labels: impl IntoIterator<Item = impl Into<SharedString>>,
    chosen: usize,
    on_pick: impl Fn(usize, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let on_pick: OnPick = Rc::new(on_pick);
    let buttons = labels.into_iter().enumerate().map(|(n, label)| {
        let on_pick = on_pick.clone();
        toggle(format!("{id}-{n}"), label, n == chosen, cx)
            .on_click(move |_, window, cx| on_pick(n, window, cx))
    });
    h_flex()
        .flex_wrap()
        .gap_1()
        .children(buttons.collect::<Vec<_>>())
        .into_any_element()
}

/// Hours of a day against its quota.
/// Its parts are `rail-{key}-existing` and `rail-{key}-planned`.
pub fn quota_rail(
    key: impl std::fmt::Display,
    existing: f64,
    planned: f64,
    quota: f64,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let part = |name: &str, hours: f64, color: crate::theme::Color| {
        let id = SharedString::from(format!("rail-{key}-{name}"));
        let share = (hours / quota.max(1.0)).clamp(0.0, 1.0) as f32;
        grow(id.clone(), share, move |share| {
            let part = div().id(id).test_support();
            part.h_full()
                .w(relative(share))
                .bg(color)
                .into_any_element()
        })
    };
    let over = existing + planned > quota + 1e-6;
    let fill = if over { theme.info } else { theme.success };
    h_flex()
        .h(px(4.))
        .w_full()
        .overflow_hidden()
        .rounded_full()
        .bg(theme.secondary)
        .child(part("existing", existing, theme.muted_foreground))
        .child(part("planned", planned, fill))
}

/// A text box with a name tests and screen readers find it by; `text` is what it holds.
pub fn text_box<S: EntityInputHandler>(
    id: impl Into<ElementId>,
    state: &Entity<S>,
    text: impl Into<SharedString>,
    field: impl IntoElement,
) -> impl IntoElement {
    let id = id.into();
    #[cfg(test)]
    ime::remember(&id, state);
    #[cfg(not(test))]
    let _ = state;
    let field = div().id(id).aria_label(text).child(field);
    field.test_support()
}

/// The same, for a box that takes the height its column has left.
pub fn tall_text_box<S: EntityInputHandler>(
    id: impl Into<ElementId>,
    state: &Entity<S>,
    text: impl Into<SharedString>,
    field: impl IntoElement,
) -> impl IntoElement {
    let id = id.into();
    #[cfg(test)]
    ime::remember(&id, state);
    #[cfg(not(test))]
    let _ = state;
    let field = v_flex().id(id).aria_label(text).flex_grow(1.).child(field);
    field.test_support()
}

/// Typing through an input method in tests, which have to know the box's state.
#[cfg(test)]
pub mod ime {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::rc::Rc;

    use gpui_kit::test::{TestInput, TestWindowExt as _};
    use gpui_kit::*;

    type Send = Rc<dyn Fn(&str, bool, &mut Window, &mut App)>;

    thread_local! {
        static BOXES: RefCell<HashMap<ElementId, Send>> = RefCell::default();
    }

    pub(super) fn remember<S: EntityInputHandler>(id: &ElementId, state: &Entity<S>) {
        let (key, id, state) = (id.clone(), id.clone(), state.downgrade());
        let send = move |text: &str, commit: bool, window: &mut Window, cx: &mut App| {
            let state = state.upgrade().expect("the box is on screen");
            let bounds = window.find(id.clone()).bounds();
            let mut input = TestInput::new(ElementInputHandler::new(bounds, state), window);
            if commit {
                input.commit_text(text, cx);
            } else {
                input.compose_text(None, text, None, cx);
            }
        };
        BOXES.with_borrow_mut(|boxes| boxes.insert(key, Rc::new(send)));
    }

    pub fn send(id: &'static str, text: &str, commit: bool, window: &mut Window, cx: &mut App) {
        let send = BOXES.with_borrow(|boxes| boxes.get(&ElementId::from(id)).cloned());
        send.expect("a text box with that id")(text, commit, window, cx);
    }
}
