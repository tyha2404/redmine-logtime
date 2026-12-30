//! The command palette: every command that can run now, found by a few letters.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::input::{Enter, Escape, Input, InputEvent, InputState, MoveDown, MoveUp};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::*;
use logtime_core::find::fold;

use crate::OpenPalette;
use crate::menus::{self, CommandSpec};
use crate::motion::enter;
use crate::widgets::{Tone, note, text_box};

pub enum Event {
    Close,
    Run(&'static CommandSpec),
}

impl EventEmitter<Event> for Palette {}

pub struct Palette {
    input: Entity<InputState>,
    /// What can run where the focus was.
    offered: Vec<&'static CommandSpec>,
    active: usize,
    _sub: Subscription,
}

impl Palette {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut offered = Vec::new();
        for command in menus::commands() {
            let action = (command.make_action)();
            let known =
                window.is_action_available(&*action, cx) || cx.is_action_available(&*action);
            if known && !action.partial_eq(&OpenPalette) {
                offered.push(command);
            }
        }
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Gõ tên lệnh…"));
        input.read(cx).focus_handle(cx).focus(window, cx);
        let _sub = cx.subscribe(&input, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.active = 0;
                cx.notify();
            }
        });
        Self {
            input,
            offered,
            active: 0,
            _sub,
        }
    }

    /// The offered commands that hold every typed word, accents or not.
    fn found(&self, cx: &App) -> Vec<&'static CommandSpec> {
        let typed = fold(&self.input.read(cx).value());
        let holds = |c: &&&CommandSpec| {
            let label = fold(c.label);
            typed.split_whitespace().all(|word| label.contains(word))
        };
        self.offered.iter().filter(holds).copied().collect()
    }

    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let count = self.found(cx).len() as isize;
        if count > 0 {
            self.active = (self.active as isize + by).rem_euclid(count) as usize;
        }
        cx.notify();
    }

    fn row(&self, n: usize, command: &'static CommandSpec, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let active = n == self.active;
        h_flex()
            .id(("palette-item", n))
            .test_support()
            .aria_label(command.label)
            .aria_selected(active)
            .justify_between()
            .gap_2()
            .px_2()
            .py_1()
            .rounded(theme.radius)
            .text_sm()
            .cursor_pointer()
            .hover(|row| row.bg(theme.list_hover))
            .bg(match active {
                true => theme.list_active,
                false => transparent_black(),
            })
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(Event::Run(command))))
            .child(command.label)
            .child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(command.keys()),
            )
            .into_any_element()
    }
}

impl Render for Palette {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let found = self.found(cx);
        let rows: Vec<_> = found
            .iter()
            .enumerate()
            .map(|(n, command)| self.row(n, command, cx))
            .collect();
        let none = rows
            .is_empty()
            .then(|| note("palette-empty", "Không có lệnh nào khớp.", Tone::Muted, cx));
        let typed = self.input.read(cx).value();
        let field = Input::new(&self.input).small();
        let theme = cx.theme();
        let panel = v_flex()
            .w(px(420.))
            .max_w_full()
            .p_2()
            .gap_1()
            .bg(theme.popover)
            .border_1()
            .border_color(theme.border)
            .rounded(theme.radius_lg)
            .shadow_lg()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(text_box("palette-input", &self.input, typed, field))
            .children(none)
            .children(rows);
        div()
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .items_start()
            .justify_center()
            .pt(px(48.))
            .bg(theme.overlay)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_, _, _, cx| cx.emit(Event::Close)),
            )
            .capture_action(cx.listener(|this, _: &MoveUp, _, cx| {
                cx.stop_propagation();
                this.step(-1, cx);
            }))
            .capture_action(cx.listener(|this, _: &MoveDown, _, cx| {
                cx.stop_propagation();
                this.step(1, cx);
            }))
            .capture_action(cx.listener(|this, _: &Enter, _, cx| {
                cx.stop_propagation();
                if let Some(command) = this.found(cx).get(this.active).copied() {
                    cx.emit(Event::Run(command));
                }
            }))
            .capture_action(cx.listener(|_, _: &Escape, _, cx| {
                cx.stop_propagation();
                cx.emit(Event::Close);
            }))
            .child(enter("palette", panel))
    }
}
