//! "Tài khoản": the connection to Redmine and to Google Chat.

use gpui_kit::base::Disableable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::{Sizable as _, h_flex};
use gpui_kit::*;
use logtime_service::Storage;

use super::card;
use super::{SettingsPage, said};
use crate::setup::normalize_url;
use crate::widgets::{Tone, field, section};
use crate::{model, runtime};

impl SettingsPage {
    pub(super) fn account(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        vec![self.redmine(cx), self.google.clone().into_any_element()]
    }

    fn test_connection(&mut self, cx: &mut Context<Self>) {
        let url = normalize_url(&Self::typed(&self.boxes.url, cx));
        let key = Self::typed(&self.boxes.key, cx).trim().to_string();
        let self_signed = self.draft.accept_invalid_certs;
        let service = model::service(cx);
        self.checking = true;
        self.connection = None;
        cx.notify();
        cx.spawn(async move |page, cx| {
            let answer = runtime::run(async move {
                let key = (!key.is_empty()).then_some(key.as_str());
                service.test_connection(&url, key, self_signed).await
            })
            .await;
            let _ = page.update(cx, |page, cx| {
                page.checking = false;
                page.connection = Some(match answer {
                    Ok(user) => {
                        let (name, login) = (user.display_name(), &user.login);
                        let text = format!("Kết nối được. Bạn đang đăng nhập là {name} ({login}).");
                        (text.into(), Tone::Good)
                    }
                    Err(failure) => (failure.message.into(), Tone::Bad),
                });
                cx.notify();
            });
        })
        .detach();
    }

    fn forget_key(&mut self, cx: &mut Context<Self>) {
        self.forgetting_key = false;
        self.checking = true;
        cx.notify();
        let service = model::service(cx);
        cx.spawn(async move |page, cx| {
            let answer = runtime::run(async move { service.remove_api_key() }).await;
            let _ = page.update(cx, |page, cx| {
                page.checking = false;
                page.connection = Some(match answer {
                    Ok(()) => ("Đã xoá API key khỏi máy.".into(), Tone::Good),
                    Err(failure) => (failure.message.into(), Tone::Bad),
                });
                cx.notify();
            });
        })
        .detach();
    }

    fn redmine(&self, cx: &mut Context<Self>) -> AnyElement {
        let service = model::service(cx);
        let has_key = service.has_api_key();
        let key_label = match (has_key, service.secret_storage()) {
            (false, _) => "API key",
            (true, Storage::Keychain) if cfg!(target_os = "macos") => {
                "API key: đã lưu trong Keychain, nhập key mới để thay"
            }
            (true, Storage::Keychain) => {
                "API key: đã lưu trong kho mật khẩu của máy, nhập key mới để thay"
            }
            (true, Storage::File) => "API key: đã lưu trên máy, nhập key mới để thay",
        };
        let no_url = Self::typed(&self.boxes.url, cx).trim().is_empty();
        let certs = Checkbox::new("settings-self-signed")
            .label("Chấp nhận chứng chỉ SSL tự ký (chỉ dùng cho Redmine nội bộ)")
            .checked(self.draft.accept_invalid_certs)
            .on_click(cx.listener(|this, checked, _, cx| {
                this.draft.accept_invalid_certs = *checked;
                this.changed(cx);
            }));
        let test = Button::new("settings-test")
            .small()
            .label(if self.checking {
                "Đang kiểm tra…"
            } else {
                "Kiểm tra kết nối"
            })
            .disabled(self.checking || no_url)
            .on_click(cx.listener(|this, _, _, cx| this.test_connection(cx)));
        // Asked once more: the app is of no use without the key.
        let (id, label) = match self.forgetting_key {
            true => ("settings-forget-key-confirm", "Xác nhận xoá API key"),
            false => ("settings-forget-key", "Xoá API key"),
        };
        let forget = has_key.then(|| {
            Button::new(id)
                .small()
                .danger()
                .outline()
                .label(label)
                .disabled(self.checking)
                .on_click(cx.listener(|this, _, _, cx| {
                    if this.forgetting_key {
                        return this.forget_key(cx);
                    }
                    this.forgetting_key = true;
                    cx.notify();
                }))
        });
        card(cx)
            .child(section("Kết nối Redmine"))
            .child(field(
                "Địa chỉ Redmine",
                Self::text_box("settings-url", &self.boxes.url, cx),
                cx,
            ))
            // The key itself is never put in a label: a screen reader would say it.
            .child(field(
                key_label,
                crate::widgets::text_box(
                    "settings-key",
                    &self.boxes.key,
                    "API key",
                    gpui_kit::component::input::Input::new(&self.boxes.key).small(),
                ),
                cx,
            ))
            .child(certs)
            .children(said("settings-connection", &self.connection, cx))
            .child(h_flex().flex_wrap().gap_2().child(test).children(forget))
            .into_any_element()
    }
}
