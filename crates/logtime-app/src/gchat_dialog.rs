//! "Lấy từ Google Chat": the user picks their own messages from a group and a range of days.

use std::collections::HashSet;
use std::rc::Rc;

use chrono::{Days, NaiveDate};
use gpui_kit::base::Disableable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use logtime_config::UiState;
use logtime_service::{ChatMessage, ChatSpace, MAX_RANGE_DAYS, chat_text};

use crate::OpenSettings;
use crate::date_range::{Changed, DateRange};
use crate::model::calendar::today;
use crate::widgets::{Choice, Tone, field, note, skeleton};
use crate::{model, runtime};

type OnInsert = Rc<dyn Fn(Vec<ChatMessage>, &mut Window, &mut App)>;

pub struct GchatDialog {
    connected: bool,
    /// None while they are read.
    spaces: Option<Vec<ChatSpace>>,
    space: Option<usize>,
    range: Entity<DateRange>,
    /// None until the first answer.
    messages: Option<Vec<ChatMessage>>,
    /// Unticked messages, by name.
    off: HashSet<String>,
    loading: bool,
    error: Option<SharedString>,
    /// Only the answer to the newest request is kept.
    request: u64,
    on_insert: OnInsert,
    _subs: Vec<Subscription>,
}

/// Opens the picker on `range`, or on the last 7 days.
pub fn open(
    range: Option<(NaiveDate, NaiveDate)>,
    on_insert: impl Fn(Vec<ChatMessage>, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let (from, to) = range.unwrap_or((today() - Days::new(6), today()));
    let dialog = cx.new(|cx| GchatDialog::new(from, to, Rc::new(on_insert), cx));
    window.open_dialog(cx, move |frame, _, _| {
        frame
            .title("Lấy báo cáo từ Google Chat")
            .w(px(560.))
            .close_button(false)
            .overlay_closable(false)
            .child(dialog.clone())
    });
}

impl GchatDialog {
    fn new(from: NaiveDate, to: NaiveDate, on_insert: OnInsert, cx: &mut Context<Self>) -> Self {
        let range = cx.new(|_| DateRange::new(from, to, MAX_RANGE_DAYS));
        let changed = cx.subscribe(&range, |this, _, _: &Changed, cx| this.read(cx));
        let mut dialog = Self {
            connected: model::service(cx).gchat_status().connected,
            spaces: None,
            space: None,
            range,
            messages: None,
            off: HashSet::new(),
            loading: false,
            error: None,
            request: 0,
            on_insert,
            _subs: vec![changed],
        };
        if dialog.connected {
            dialog.read_spaces(cx);
        }
        dialog
    }

    fn read_spaces(&mut self, cx: &mut Context<Self>) {
        self.error = None;
        let service = model::service(cx);
        let last = UiState::load(service.paths()).gchat_space;
        cx.spawn(async move |dialog, cx| {
            let answer = runtime::run(async move { service.gchat_spaces().await }).await;
            let _ = dialog.update(cx, |dialog, cx| {
                match answer {
                    Ok(spaces) => {
                        let known = spaces.iter().position(|s| Some(&s.name) == last.as_ref());
                        dialog.space = known.or((!spaces.is_empty()).then_some(0));
                        dialog.spaces = Some(spaces);
                        dialog.read(cx);
                    }
                    Err(failure) => dialog.error = Some(failure.message.into()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn chosen_space(&self) -> Option<&ChatSpace> {
        self.spaces.as_ref()?.get(self.space?)
    }

    /// Reads the messages of the chosen group and range.
    fn read(&mut self, cx: &mut Context<Self>) {
        let Some(space) = self.chosen_space().map(|s| s.name.clone()) else {
            return;
        };
        self.request += 1;
        self.loading = true;
        self.error = None;
        cx.notify();
        let request = self.request;
        let range = self.range.read(cx);
        let (from, to) = (range.from, range.to);
        let service = model::service(cx);
        cx.spawn(async move |dialog, cx| {
            let (asked, group) = (service.clone(), space.clone());
            let answer =
                runtime::run(async move { asked.gchat_messages(&group, from, to).await }).await;
            // A late answer is of a group or range the user has left.
            if !dialog
                .read_with(cx, |d, _| d.request == request)
                .unwrap_or(false)
            {
                return;
            }
            if answer.is_ok() {
                // Only a convenience: failing to remember the group is not worth a word.
                let _ = runtime::run(async move {
                    let _ = UiState::update(service.paths(), |ui| ui.gchat_space = Some(space));
                    Ok(())
                })
                .await;
            }
            let _ = dialog.update(cx, |dialog, cx| {
                if dialog.request != request {
                    return;
                }
                dialog.loading = false;
                match answer {
                    Ok(messages) => {
                        dialog.messages = Some(messages);
                        dialog.off.clear();
                    }
                    Err(failure) => dialog.error = Some(failure.message.into()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn picked(&self) -> Vec<ChatMessage> {
        let messages = self.messages.iter().flatten();
        let on = messages.filter(|m| !self.off.contains(&m.name));
        on.cloned().collect()
    }

    fn insert(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let picked = self.picked();
        if picked.is_empty() || self.loading {
            return;
        }
        window.close_dialog(cx);
        let on_insert = self.on_insert.clone();
        // The page this goes to may be the one that opened the dialog: let this update end first.
        window.defer(cx, move |window, cx| on_insert(picked, window, cx));
    }

    fn filters(&self, cx: &mut Context<Self>) -> AnyElement {
        let spaces = self.spaces.iter().flatten();
        let names: Vec<_> = spaces.map(|s| s.display_name.clone()).collect();
        let empty = match &self.spaces {
            None => "Đang tải…",
            Some(_) => "Bạn chưa ở group nào",
        };
        let dialog = cx.entity();
        let nothing = names.is_empty();
        let group = Choice::new("chat-space", names, self.space, move |n, _, cx| {
            dialog.update(cx, |dialog, cx| {
                dialog.space = Some(n);
                dialog.messages = None;
                dialog.read(cx);
            });
        })
        .empty(empty)
        .disabled(nothing);
        let reload = Button::new("chat-reload")
            .small()
            .label(if self.loading {
                "Đang tải…"
            } else {
                "Tải lại"
            })
            .disabled(self.loading)
            .on_click(cx.listener(|this, _, _, cx| {
                if this.spaces.is_none() {
                    this.read_spaces(cx);
                } else {
                    this.read(cx);
                }
            }));
        v_flex()
            .gap_2()
            .child(field("Group", group, cx))
            .child(field(
                "Khoảng ngày",
                h_flex()
                    .items_start()
                    .gap_2()
                    .child(self.range.clone())
                    .child(reload),
                cx,
            ))
            .into_any_element()
    }

    fn message(&self, n: usize, message: &ChatMessage, cx: &mut Context<Self>) -> AnyElement {
        let name = message.name.clone();
        let sent = chat_text::sent_at(message);
        let muted = cx.theme().muted_foreground;
        let tick = Checkbox::new(("chat-message", n))
            .accessibility_label(format!("{sent}: {}", message.text))
            .checked(!self.off.contains(&name))
            .on_click(cx.listener(move |this, on: &bool, _, cx| {
                if *on {
                    this.off.remove(&name);
                } else {
                    this.off.insert(name.clone());
                }
                cx.notify();
            }));
        let text = v_flex()
            .flex_1()
            .min_w_0()
            .child(div().text_xs().text_color(muted).child(sent))
            .child(div().text_sm().child(message.text.clone()));
        h_flex()
            .items_start()
            .gap_2()
            .child(tick)
            .child(text)
            .into_any_element()
    }

    fn messages(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Some(messages) = &self.messages else {
            let waiting = self.error.is_none() && (self.loading || self.spaces.is_none());
            return waiting.then(|| skeleton("chat-loading", 3, cx).into_any_element());
        };
        if messages.is_empty() {
            let text = "Không có tin nhắn nào của bạn trong khoảng ngày này.";
            return Some(note("chat-empty", text, Tone::Muted, cx).into_any_element());
        }
        let rows = messages.iter().enumerate();
        let rows: Vec<_> = rows.map(|(n, m)| self.message(n, m, cx)).collect();
        let list = v_flex()
            .max_h(px(220.))
            .overflow_y_scrollbar()
            .gap_2()
            .children(rows);
        Some(list.into_any_element())
    }
}

impl Render for GchatDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let main = if self.connected {
            let count = self.picked().len();
            let label = match count {
                0 => "Đưa vào báo cáo".to_string(),
                n => format!("Đưa {n} tin vào báo cáo"),
            };
            Button::new("chat-insert")
                .label(label)
                .disabled(count == 0 || self.loading)
                .on_click(cx.listener(|this, _, window, cx| this.insert(window, cx)))
        } else {
            Button::new("chat-settings")
                .label("Mở Cài đặt")
                .on_click(|_, window, cx| {
                    window.close_dialog(cx);
                    cx.dispatch_action(&OpenSettings);
                })
        };
        let intro = if self.connected {
            "Chỉ lấy tin nhắn do bạn gửi. Bỏ tick những tin không phải báo cáo."
        } else {
            "Chưa kết nối Google Chat. Vào Cài đặt → Google Chat để kết nối trước."
        };
        let error = self.error.clone();
        v_flex()
            .gap_3()
            .child(div().text_sm().child(intro))
            .when(self.connected, |body| {
                body.child(self.filters(cx)).children(self.messages(cx))
            })
            .children(error.map(|e| note("chat-error", e, Tone::Bad, cx)))
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("chat-cancel")
                            .label("Huỷ")
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(main.primary()),
            )
    }
}
