//! The command palette, and where the keyboard goes when what it was in is gone.

use gpui_kit::component::WindowExt as _;
use gpui_kit::*;

use super::{Page, Workspace};
use crate::palette::{Event, Palette};

/// The palette while it is open.
pub(super) struct OpenedPalette {
    pub view: Entity<Palette>,
    /// What had the focus.
    before: Option<FocusHandle>,
    _sub: Subscription,
}

impl Workspace {
    pub(super) fn open_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() || self.setup.is_some() {
            return;
        }
        let before = window.focused(cx);
        let view = cx.new(|cx| Palette::new(window, cx));
        let _sub = cx.subscribe_in(&view, window, |this, _, event: &Event, window, cx| {
            this.close_palette(window, cx);
            if let Event::Run(command) = event {
                window.dispatch_action((command.make_action)(), cx);
            }
        });
        self.palette = Some(OpenedPalette { view, before, _sub });
        cx.notify();
    }

    fn close_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.palette.take().and_then(|p| p.before) {
            Some(before) => window.focus(&before, cx),
            None => self.focus_page(window, cx),
        }
        cx.notify();
    }

    /// Gives the keyboard to the page on screen.
    pub(super) fn focus_page(&self, window: &mut Window, cx: &mut App) {
        let page = match self.page {
            _ if self.setup.is_some() => None,
            Page::Calendar => Some(self.calendar_page.read(cx).focus.clone()),
            Page::Report => Some(self.report_page.read(cx).focus_handle(cx)),
            Page::Settings => Some(self.settings_page.read(cx).focus.clone()),
            Page::Leave | Page::History => None,
        };
        window.focus(page.as_ref().unwrap_or(&self.focus), cx);
    }

    /// The control in use went away: its closest neighbour, else the page, takes over.
    pub(super) fn focus_lost(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(near) = window.focus_lost_restore_target(cx) {
            window.focus(&near, cx);
        } else if !window.has_active_dialog(cx) {
            self.focus_page(window, cx);
        }
    }

    /// Runs `then` with the window once the running action is over, unless a dialog is open.
    pub(super) fn when_free(
        &self,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let (this, window) = (cx.entity().downgrade(), self.window);
        cx.defer(move |cx| {
            let _ = window.update(cx, |_, window, cx| {
                if !window.has_active_dialog(cx) {
                    let _ = this.update(cx, |this, cx| then(this, window, cx));
                }
            });
        });
    }
}
