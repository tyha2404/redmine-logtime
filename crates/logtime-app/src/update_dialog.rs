//! "Có bản mới": what is new, then one click to download, install and restart.

use gpui_kit::base::{Disableable as _, TestSupportExt as _};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::*;

use crate::APP_VERSION;
use crate::model::kept::Kept;
use crate::model::update::Updates;
use crate::widgets::{Tone, note, section};

struct UpdateDialog {
    updates: Entity<Updates>,
    _sub: Subscription,
}

pub fn open(window: &mut Window, cx: &mut App) {
    let updates = cx.global::<Kept>().updates.clone();
    let version = updates.read(cx).found.as_ref().map(|r| r.version.clone());
    let title = format!("Có bản mới {}", version.unwrap_or_default());
    let dialog = cx.new(|cx| UpdateDialog {
        _sub: cx.observe(&updates, |_, _, cx| cx.notify()),
        updates: updates.clone(),
    });
    window.open_dialog(cx, move |frame, _, cx| {
        let free = updates.read(cx).installing.is_none();
        frame
            .title(title.clone())
            .w(px(480.))
            .close_button(false)
            .overlay_closable(false)
            .keyboard(free)
            .child(dialog.clone())
    });
}

/// How far the download is, as a bar and in words.
pub fn progress(share: f32, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let text = match share < 1. {
        true => format!("Đang tải {}%…", (share * 100.).round()),
        false => "Đang cài, app sẽ khởi động lại…".into(),
    };
    let done = div()
        .h_full()
        .w(relative(share.clamp(0., 1.)))
        .rounded_full()
        .bg(theme.primary);
    v_flex()
        .gap_1()
        .child(
            div()
                .h(px(4.))
                .w_full()
                .rounded_full()
                .bg(theme.muted)
                .child(done),
        )
        .child(note("update-progress", text, Tone::Muted, cx))
        .into_any_element()
}

impl Render for UpdateDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let updates = self.updates.read(cx);
        let busy = updates.installing.is_some();
        let failed = updates.install_error.clone();
        let intro = format!(
            "Bạn đang dùng bản {APP_VERSION}. App sẽ tải bản mới, cài rồi tự khởi động lại; cài đặt và đăng nhập được giữ nguyên."
        );
        let notes = updates.found.as_ref().and_then(|r| r.notes.clone());
        let notes = notes.map(|text| {
            // As long as the release says; the buttons stay on screen.
            let text = div()
                .id("update-notes")
                .test_support()
                .aria_label(text.clone())
                .max_h(px(200.))
                .child(
                    div()
                        .max_h(px(200.))
                        .overflow_y_scrollbar()
                        .text_sm()
                        .child(text),
                );
            v_flex().gap_1().child(section("Có gì mới")).child(text)
        });
        let action = match (busy, &failed) {
            (true, _) => "Đang cập nhật…",
            (false, Some(_)) => "Thử lại",
            (false, None) => "Cập nhật và khởi động lại",
        };
        let later = Button::new("update-later")
            .label("Để sau")
            .disabled(busy)
            .on_click(|_, window, cx| window.close_dialog(cx));
        let install = Button::new("update-install")
            .primary()
            .label(action)
            .disabled(busy)
            .on_click(cx.listener(|this, _, _, cx| {
                this.updates.update(cx, |updates, cx| updates.install(cx));
            }));
        v_flex()
            .gap_3()
            .child(note("update-intro", intro, Tone::Plain, cx))
            .children(notes)
            .children(updates.installing.map(|share| progress(share, cx)))
            .children(failed.map(|e| note("update-error", e, Tone::Bad, cx)))
            .child(
                h_flex()
                    .w_full()
                    .flex_wrap()
                    .justify_end()
                    .gap_2()
                    .child(later)
                    .child(install),
            )
    }
}
