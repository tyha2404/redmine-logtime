//! Leaving Settings with changes that are not saved: stay, drop them, or save them and go.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{WindowExt as _, h_flex};
use gpui_kit::*;

use super::{Page, Workspace};
use crate::settings::{Event, SettingsPage};
use crate::{leaving, model};

impl Workspace {
    pub(super) fn ask_about_settings(&mut self, page: Page, cx: &mut Context<Self>) {
        self.when_free(cx, move |_, window, cx| ask(cx.entity(), page, window, cx));
    }

    pub(super) fn settings_answered(
        &mut self,
        _: Entity<SettingsPage>,
        event: &Event,
        cx: &mut Context<Self>,
    ) {
        let next = self.after_save.take();
        if let Event::Saved = event {
            // The address or the key may be another one.
            if model::service(cx).is_configured() {
                self.session.update(cx, |s, cx| s.load(cx));
            }
            if let Some(page) = next {
                self.go(page, cx);
            }
        }
    }
}

fn ask(workspace: Entity<Workspace>, page: Page, window: &mut Window, cx: &mut App) {
    window.open_dialog(cx, move |dialog, _, _| {
        let (drop, save) = (workspace.clone(), workspace.clone());
        let stay = Button::new("unsaved-stay")
            .label("Ở lại")
            .on_click(|_, window, cx| window.close_dialog(cx));
        let drop = Button::new("unsaved-discard")
            .danger()
            .outline()
            .label("Bỏ thay đổi")
            .on_click(move |_, window, cx| {
                window.close_dialog(cx);
                drop.update(cx, |this, cx| {
                    this.settings_page.update(cx, |p, cx| p.reset(window, cx));
                    leaving::set_unsaved(false, cx);
                    this.go(page, cx);
                });
            });
        let save = Button::new("unsaved-save")
            .primary()
            .label("Lưu rồi chuyển")
            .on_click(move |_, window, cx| {
                window.close_dialog(cx);
                save.update(cx, |this, cx| {
                    this.after_save = Some(page);
                    this.settings_page.update(cx, |p, cx| p.save(window, cx));
                });
            });
        let text = "Bạn đã sửa cài đặt nhưng chưa lưu. Rời trang này thì mất các thay đổi đó.";
        dialog
            .title("Lưu cài đặt?")
            .child(div().text_sm().child(text))
            .footer(
                h_flex()
                    .w_full()
                    .flex_wrap()
                    .justify_end()
                    .gap_2()
                    .child(stay)
                    .child(drop)
                    .child(save),
            )
    });
}
