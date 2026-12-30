//! "Phiên bản": this version, whether a newer one is out and how to get it, and the log.

use std::time::Duration;

use gpui_kit::base::Disableable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use logtime_service::update::INSTALL_COMMAND;

use super::card;
use super::{SettingsPage, hint, said};
use crate::model::update::Updates;
use crate::widgets::{Tone, note, section};
use crate::{APP_VERSION, model, update_dialog};

/// Where the search for a new version is.
fn state(updates: &Updates) -> Option<(String, Tone)> {
    let at = updates.checked.map(|at| at.format("%H:%M"));
    let at = at.map_or_else(String::new, |at| format!(" Kiểm tra lúc {at}."));
    if updates.checking {
        return Some(("Đang kiểm tra bản mới…".into(), Tone::Muted));
    }
    match &updates.found {
        Some(release) if updates.installable() => {
            Some((format!("Có bản {}.{at}", release.version), Tone::Good))
        }
        Some(release) => {
            let version = &release.version;
            let text = format!(
                "Có bản {version}, nhưng app không tự cài được bản này trên máy bạn. Dùng lệnh cài dưới đây.{at}"
            );
            Some((text, Tone::Warn))
        }
        // The error says the rest.
        None if updates.error.is_some() => None,
        None if updates.checked.is_some() => Some((format!("Đã là bản mới nhất.{at}"), Tone::Good)),
        None => None,
    }
}

impl SettingsPage {
    pub(super) fn about(&self, cx: &mut Context<Self>) -> AnyElement {
        let version = format!("Bản đang dùng {APP_VERSION}");
        let updates = self.updates.read(cx);
        let (checking, installable) = (updates.checking, updates.installable());
        let state = state(updates).map(|(text, tone)| note("update-state", text, tone, cx));
        let error = updates.error.clone();
        let error = error.map(|text| note("update-error", text, Tone::Bad, cx));
        let check = Button::new("settings-check-update")
            .small()
            .label("Kiểm tra bản cập nhật")
            .disabled(checking || updates.installing.is_some())
            .on_click(cx.listener(|this, _, _, cx| {
                this.updates.update(cx, |updates, cx| updates.check(cx));
            }));
        let install = Button::new("settings-update")
            .primary()
            .small()
            .label("Cập nhật…")
            .on_click(|_, window, cx| update_dialog::open(window, cx));
        let logs = Button::new("settings-open-logs")
            .small()
            .label("Mở thư mục log")
            .on_click(cx.listener(|this, _, _, cx| {
                let opened = model::service(cx).open_log_folder();
                this.app_said = opened.err().map(|f| (f.message.into(), Tone::Bad));
                cx.notify();
            }));
        let how = match updates.found {
            Some(_) => {
                "Hoặc thoát app, chạy lệnh dưới trong Terminal rồi mở lại. Cài đặt và API key được giữ nguyên."
            }
            None => "Lệnh này cài app trên máy mới, và cập nhật lên bản mới nhất khi chạy lại.",
        };
        let why = "Gặp lỗi? Gửi kèm file log khi báo lỗi. Log không chứa API key, mật khẩu hay nội dung báo cáo.";
        card(cx)
            .child(section("Phiên bản"))
            .child(note("settings-version", version, Tone::Plain, cx))
            .children(state)
            .children(error)
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .child(check)
                    .when(installable, |line| line.child(install)),
            )
            .child(hint(how, cx))
            .child(self.command(cx))
            .child(hint(why, cx))
            .children(said("settings-app-error", &self.app_said, cx))
            .child(h_flex().child(logs))
            .into_any_element()
    }

    /// The install command, and a button that copies it.
    fn command(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let copy = Button::new("update-copy")
            .small()
            .label(if self.copied {
                "Đã chép"
            } else {
                "Chép lệnh"
            })
            .on_click(cx.listener(|this, _, _, cx| this.copy_command(cx)));
        let text = note("update-command", INSTALL_COMMAND, Tone::Plain, cx);
        let theme = cx.theme();
        h_flex()
            .gap_2()
            .items_center()
            .p_2()
            .rounded(theme.radius)
            .bg(theme.background)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .font_family(theme.mono_font_family.clone())
                    .child(text),
            )
            .child(copy)
    }

    fn copy_command(&mut self, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(INSTALL_COMMAND.into()));
        self.copied = true;
        cx.notify();
        cx.spawn(async move |page, cx| {
            cx.background_executor().timer(Duration::from_secs(2)).await;
            let _ = page.update(cx, |page, cx| {
                page.copied = false;
                cx.notify();
            });
        })
        .detach();
    }
}
