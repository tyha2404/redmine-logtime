//! Google sign-in for reading reports from Chat. Kept on its own, not with "Lưu cài đặt".

use std::sync::Mutex;

use gpui_kit::base::Disableable as _;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::h_flex;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::*;
use logtime_service::GchatStatus;

use super::card;
use super::{Said, hint, said};
use crate::widgets::{Tone, field, note, section, text_box};
use crate::{model, runtime};

pub struct GoogleCard {
    /// None until the secrets were read.
    status: Option<GchatStatus>,
    client_id: Entity<InputState>,
    secret: Entity<InputState>,
    connecting: bool,
    said: Option<Said>,
    _subs: Vec<Subscription>,
}

impl GoogleCard {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hint = "…apps.googleusercontent.com";
        let client_id = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let secret = cx.new(|cx| InputState::new(window, cx).masked(true));
        let subs = [&client_id, &secret].map(|input| {
            cx.subscribe(input, |_, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            })
        });
        Self {
            status: None,
            client_id,
            secret,
            connecting: false,
            said: None,
            _subs: subs.into(),
        }
    }

    pub fn read(&mut self, cx: &mut Context<Self>) {
        let service = model::service(cx);
        cx.spawn(async move |card, cx| {
            let answer = runtime::run(async move { Ok(service.gchat_status()) }).await;
            let _ = card.update(cx, |card, cx| {
                card.status = Some(answer.unwrap_or_default());
                cx.notify();
            });
        })
        .detach();
    }

    fn connect(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.connecting {
            return;
        }
        self.connecting = true;
        self.said = None;
        cx.notify();
        let id = self.client_id.read(cx).value().to_string();
        let secret = self.secret.read(cx).value().to_string();
        let service = model::service(cx);
        cx.spawn_in(window, async move |card, cx| {
            let answer = runtime::run(async move {
                // A browser that does not open ends the wait, and its reason is the one told.
                let failed = Mutex::new(None);
                let open = |url: &str| {
                    if let Err(failure) = service.open_browser(url) {
                        *failed.lock().unwrap() = Some(failure);
                        service.gchat_cancel_connect();
                    }
                };
                let answer = service.gchat_connect(&id, &secret, &open).await;
                match failed.into_inner().unwrap() {
                    Some(failure) => Err(failure),
                    None => answer,
                }
            })
            .await;
            let _ = card.update_in(cx, |card, window, cx| {
                card.connecting = false;
                card.said = Some(match answer {
                    Ok(status) => {
                        card.status = Some(status);
                        card.secret
                            .update(cx, |input, cx| input.set_value("", window, cx));
                        let text = "Đã kết nối. Vào Ghi logtime, bấm Lấy từ Google Chat.";
                        (text.into(), Tone::Good)
                    }
                    Err(failure) if failure.kind == "cancelled" => {
                        (failure.message.into(), Tone::Muted)
                    }
                    Err(failure) => (failure.message.into(), Tone::Bad),
                });
                cx.notify();
            });
        })
        .detach();
    }

    fn disconnect(&mut self, cx: &mut Context<Self>) {
        self.said = None;
        let service = model::service(cx);
        cx.spawn(async move |card, cx| {
            let answer = runtime::run(async move { service.gchat_disconnect().await }).await;
            let _ = card.update(cx, |card, cx| {
                match answer {
                    Ok(status) => card.status = Some(status),
                    Err(failure) => card.said = Some((failure.message.into(), Tone::Bad)),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn boxes(&self, cx: &App) -> [AnyElement; 2] {
        let id = self.client_id.read(cx).value();
        let input = |state| Input::new(state).small().disabled(self.connecting);
        let (id_box, secret_box) = (input(&self.client_id), input(&self.secret));
        let id = text_box("google-client-id", &self.client_id, id, id_box);
        // The secret is never put in a label: a screen reader would say it.
        let secret = text_box("google-secret", &self.secret, "Client secret", secret_box);
        [
            field("Client ID", id, cx).into_any_element(),
            field("Client secret", secret, cx).into_any_element(),
        ]
    }
}

impl Render for GoogleCard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let intro = "Lấy báo cáo bạn đã gửi trong group Google Chat để AI phân tích. App chỉ đọc tin nhắn của bạn, không gửi gì. Cần OAuth client loại Desktop app do admin Google Workspace của công ty tạo.";
        let body = card(cx)
            .child(section("Google Chat"))
            .child(hint(intro, cx));
        let Some(status) = &self.status else {
            return body.child(note("google-loading", "Đang kiểm tra…", Tone::Muted, cx));
        };
        if status.connected {
            let who = status.email.as_deref().filter(|e| !e.is_empty());
            let text = format!("Đã kết nối bằng {}.", who.unwrap_or("tài khoản Google"));
            let disconnect = Button::new("google-disconnect")
                .small()
                .danger()
                .outline()
                .label("Ngắt kết nối")
                .on_click(cx.listener(|this, _, _, cx| this.disconnect(cx)));
            return body
                .child(note("google-connected", text, Tone::Plain, cx))
                .children(said("google-notice", &self.said, cx))
                .child(h_flex().child(disconnect));
        }
        let empty = |input: &Entity<InputState>| input.read(cx).value().trim().is_empty();
        let missing = empty(&self.client_id) || empty(&self.secret);
        let button = if self.connecting {
            Button::new("google-cancel")
                .small()
                .label("Huỷ")
                .on_click(|_, _, cx| model::service(cx).gchat_cancel_connect())
        } else {
            Button::new("google-connect")
                .small()
                .label("Kết nối Google")
                .disabled(missing)
                .on_click(cx.listener(|this, _, window, cx| this.connect(window, cx)))
        };
        let waiting = self.connecting.then(|| {
            let text = "Đang chờ bạn đăng nhập và cho phép trong trình duyệt…";
            note("google-waiting", text, Tone::Muted, cx)
        });
        body.children(self.boxes(cx))
            .children(waiting)
            .children(said("google-notice", &self.said, cx))
            .child(h_flex().child(button))
    }
}
