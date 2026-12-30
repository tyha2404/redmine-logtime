//! First run on a new machine: only what the calendar needs, a Redmine address and an API key.

use std::time::Duration;

use gpui_kit::base::{Disableable as _, TestSupportExt as _};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::{model, runtime};

enum State {
    Idle,
    Checking,
    Failed(SharedString),
    /// Signed in; the calendar opens a moment later, so the greeting is read.
    Done(SharedString),
}

const GREETING: Duration = Duration::from_millis(1400);

/// Where the workspace goes after this screen.
pub enum Event {
    Connected,
    OpenSettings,
}

/// Adds `https://` when missing and drops trailing slashes.
pub fn normalize_url(raw: &str) -> String {
    let url = raw.trim().trim_end_matches('/');
    let has_scheme = ["http://", "https://"]
        .iter()
        .any(|s| url.to_lowercase().starts_with(s));
    if url.is_empty() || has_scheme {
        url.to_string()
    } else {
        format!("https://{url}")
    }
}

pub struct SetupPage {
    url: Entity<InputState>,
    key: Entity<InputState>,
    self_signed: bool,
    state: State,
    _subs: Vec<Subscription>,
}

impl EventEmitter<Event> for SetupPage {}

impl SetupPage {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let settings = model::service(cx).settings();
        let url = cx.new(|cx| InputState::new(window, cx).placeholder("https://redmine.congty.vn"));
        url.update(cx, |input, cx| {
            input.set_value(settings.redmine_url.clone(), window, cx)
        });
        let key = cx.new(|cx| {
            InputState::new(window, cx)
                .masked(true)
                .placeholder("40 ký tự chữ và số")
        });
        let subs = [&url, &key]
            .map(|input| {
                cx.subscribe_in(input, window, |this, _, event: &InputEvent, window, cx| {
                    if matches!(
                        event,
                        InputEvent::PressEnter {
                            secondary: false,
                            ..
                        }
                    ) {
                        this.connect(window, cx);
                    }
                })
            })
            .into();
        url.update(cx, |input, cx| input.focus(window, cx));
        Self {
            url,
            key,
            self_signed: settings.accept_invalid_certs,
            state: State::Idle,
            _subs: subs,
        }
    }

    /// Says what is missing and puts the cursor there.
    fn ask_for(
        &mut self,
        message: &'static str,
        field: Entity<InputState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.state = State::Failed(message.into());
        field.update(cx, |input, cx| input.focus(window, cx));
        cx.notify();
    }

    fn connect(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.state, State::Checking | State::Done(_)) {
            return;
        }
        let url = normalize_url(&self.url.read(cx).value());
        let key = self.key.read(cx).value().trim().to_string();
        if url.is_empty() {
            let message = "Nhập địa chỉ Redmine, ví dụ https://redmine.congty.vn";
            return self.ask_for(message, self.url.clone(), window, cx);
        }
        self.url
            .update(cx, |input, cx| input.set_value(url.clone(), window, cx));
        if key.is_empty() && !model::service(cx).has_api_key() {
            return self.ask_for("Nhập API key của bạn.", self.key.clone(), window, cx);
        }
        let self_signed = self.self_signed;
        let service = model::service(cx);
        self.state = State::Checking;
        cx.notify();
        cx.spawn(async move |page, cx| {
            let answer =
                runtime::run(async move { service.connect(&url, &key, self_signed).await }).await;
            let _ = page.update(cx, |page, cx| {
                match answer {
                    Ok(user) => {
                        let greeting = format!(
                            "Đã kết nối. Chào {}, đang mở lịch tháng.",
                            user.display_name()
                        );
                        page.state = State::Done(greeting.into());
                        cx.spawn(async move |page, cx| {
                            cx.background_executor().timer(GREETING).await;
                            let _ = page.update(cx, |_, cx| cx.emit(Event::Connected));
                        })
                        .detach();
                    }
                    Err(failure) => page.state = State::Failed(failure.message.into()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn field(
        &self,
        id: &'static str,
        label: &'static str,
        input: &Entity<InputState>,
    ) -> impl IntoElement {
        v_flex().gap_1().child(div().text_sm().child(label)).child(
            div().id(id).test_support().child(
                Input::new(input)
                    .id(format!("{id}-input"))
                    .aria_label(label),
            ),
        )
    }
}

impl Render for SetupPage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let checking = matches!(self.state, State::Checking);
        let busy = matches!(self.state, State::Checking | State::Done(_));
        let theme = cx.theme();
        let (muted, danger, success) = (theme.muted_foreground, theme.danger, theme.success);
        let notice = match &self.state {
            State::Failed(message) => Some(("setup-error", message.clone(), danger)),
            State::Done(message) => Some(("setup-done", message.clone(), success)),
            _ => None,
        };
        v_flex().id("setup").size_full().items_center().justify_center().p_6().child(
            v_flex()
                .w(px(420.))
                .max_w_full()
                .gap_3()
                .child(div().text_2xl().font_weight(FontWeight::BOLD).child("Kết nối Redmine"))
                .child(div().text_sm().text_color(muted).child(
                    "App đọc logtime của bạn để vẽ lịch tháng. Không có gì được ghi lên Redmine cho tới khi bạn bấm Ghi ngay trong hộp xác nhận.",
                ))
                .child(self.field("setup-url", "Địa chỉ Redmine", &self.url))
                .child(self.field("setup-key", "API key", &self.key))
                .child(div().text_xs().text_color(muted).child(
                    "Trên Redmine: Tài khoản của tôi, cột bên phải, mục API access key, bấm Hiện. Key chỉ lưu trên máy này.",
                ))
                .child(
                    Checkbox::new("setup-self-signed")
                        .label("Redmine nội bộ dùng chứng chỉ SSL tự ký")
                        .checked(self.self_signed)
                        .on_click(cx.listener(|this, checked, _, cx| {
                            this.self_signed = *checked;
                            cx.notify();
                        })),
                )
                .when_some(notice, |page, (id, message, color)| {
                    let notice = div().id(id).test_support().aria_label(message.clone());
                    page.child(notice.text_sm().text_color(color).child(message))
                })
                .child(
                    Button::new("setup-connect")
                        .primary()
                        .label(if checking { "Đang kết nối…" } else { "Kết nối và mở lịch" })
                        .disabled(busy)
                        .on_click(cx.listener(|this, _, window, cx| this.connect(window, cx))),
                )
                .child(
                    Button::new("setup-open-settings")
                        .ghost()
                        .label("Mở cài đặt đầy đủ")
                        .disabled(busy)
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(Event::OpenSettings))),
                ),
        )
    }
}
