//! Reports taken from Google Chat: picked in a dialog, or read for the month's short days.

use chrono::NaiveDate;
use gpui_kit::*;
use logtime_config::UiState;
use logtime_core::missing::{fill_range, reports_one_of, uncovered};
use logtime_service::{ChatMessage, chat_text};

use super::ReportPage;
use crate::model::calendar::today;
use crate::{gchat_dialog, model, runtime};

/// What becomes of the messages.
#[derive(Clone, Copy)]
pub(super) enum Then {
    /// They go after the report, for the user to check.
    Add,
    /// They become the report, which is matched at once.
    Replace,
    /// They go after the report, which is matched at once.
    Match,
}

impl ReportPage {
    /// Opens the message picker on `range`, or on the page's day.
    pub(super) fn import(
        &mut self,
        range: Option<(NaiveDate, NaiveDate)>,
        then: Then,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let page = cx.entity().downgrade();
        let one_day = self.model.read(cx).day.map(|day| (day, day));
        let insert = move |messages: Vec<ChatMessage>, _: &mut Window, cx: &mut App| {
            let _ = page.update(cx, |page, cx| {
                page.take(&messages, then, cx);
            });
        };
        gchat_dialog::open(range.or(one_day), insert, window, cx);
    }

    fn take(&mut self, messages: &[ChatMessage], then: Then, cx: &mut Context<Self>) {
        match then {
            Then::Add => self.insert(messages, cx),
            Then::Replace => self.fill_with(String::new(), messages, cx),
            Then::Match => {
                let typed = self.model.read(cx).draft.text.clone();
                self.fill_with(typed, messages, cx);
            }
        }
    }

    fn insert(&mut self, messages: &[ChatMessage], cx: &mut Context<Self>) {
        let blocks = chat_text::blocks(messages);
        let (text, added) = chat_text::append(&self.model.read(cx).draft.text, &blocks);
        let known = match blocks.len() - added {
            0 => String::new(),
            n => format!(", bỏ {n} tin đã có"),
        };
        let note = match added {
            0 => "Các tin này đã có trong ô báo cáo.".to_string(),
            n => format!(
                "Đã đưa {n} tin vào ô báo cáo{known}. Kiểm tra rồi bấm Phân tích bằng AI hoặc Khớp nhanh."
            ),
        };
        self.note = Some(note.into());
        self.model.update(cx, |m, cx| {
            m.draft.text = text;
            cx.notify();
        });
        cx.notify();
    }

    /// Matches `typed` with the messages after it.
    fn fill_with(&mut self, typed: String, messages: &[ChatMessage], cx: &mut Context<Self>) {
        let (text, _) = chat_text::append(&typed, &chat_text::blocks(messages));
        self.note = None;
        self.model.update(cx, |m, cx| {
            m.draft.text = text;
            m.analyze(true, cx);
        });
        cx.notify();
    }

    /// Reports the short days with their messages in the group last used, without asking. The
    /// picker opens for the same days when that cannot run.
    pub fn fill(&mut self, dates: Vec<NaiveDate>, window: &mut Window, cx: &mut Context<Self>) {
        self.fetch_chat(dates, Then::Replace, window, cx);
    }

    /// Adds the messages of `date` to its report and matches it, without asking.
    pub fn quick_from_chat(
        &mut self,
        date: NaiveDate,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.fetch_chat(vec![date], Then::Match, window, cx);
    }

    fn fetch_chat(
        &mut self,
        dates: Vec<NaiveDate>,
        then: Then,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((from, to)) = fill_range(&dates, today()) else {
            return;
        };
        if self.busy(cx) {
            return;
        }
        self.uncovered = Vec::new();
        let service = model::service(cx);
        let space = UiState::load(service.paths()).gchat_space;
        self.filling = true;
        cx.notify();
        cx.spawn_in(window, async move |page, cx| {
            let answer = runtime::run(async move {
                match space.filter(|_| service.gchat_status().connected) {
                    Some(space) => service.gchat_messages(&space, from, to).await,
                    None => Ok(Vec::new()),
                }
            })
            .await;
            let _ = page.update_in(cx, |page, window, cx| {
                page.filling = false;
                // The picker explains a failure better than this could.
                let mut messages = answer.unwrap_or_default();
                messages.retain(|m| reports_one_of(&dates, chat_text::sent_on(m)));
                if messages.is_empty() {
                    page.import(Some((from, to)), then, window, cx);
                } else {
                    let sent: Vec<_> = messages.iter().map(chat_text::sent_on).collect();
                    page.uncovered = uncovered(&dates, &sent);
                    page.take(&messages, then, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }
}
