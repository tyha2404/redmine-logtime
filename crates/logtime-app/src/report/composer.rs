//! The report box, the ways of reading it, and what the run is doing.

use gpui_kit::base::Disableable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Textarea;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use logtime_core::Settings;
use logtime_service::draft::hours_text;

use super::ReportPage;
use super::chat::Then;
use crate::ai_log::ai_log;
use crate::fmt;
use crate::menus::tip;
use crate::widgets::{Tone, note, tall_text_box};
use crate::{AnalyzeReport, OpenSettings, QuickMatch};

impl ReportPage {
    pub(super) fn run(&mut self, quick: bool, cx: &mut Context<Self>) {
        if self.busy(cx) {
            return;
        }
        self.note = None;
        self.model.update(cx, |m, cx| m.analyze(quick, cx));
    }

    fn tools(&self, cx: &mut Context<Self>) -> AnyElement {
        let busy = self.busy(cx);
        let report = self.model.read(cx);
        let empty = report.draft.text.trim().is_empty();
        let analyzed = report.draft.view().is_some();
        let analyze = if analyzed {
            "Phân tích lại"
        } else {
            "Phân tích bằng AI"
        };
        let run = |quick: bool| {
            cx.listener(move |this: &mut Self, _: &ClickEvent, _, cx| this.run(quick, cx))
        };
        let mut analyze = Button::new("report-analyze")
            .label(analyze)
            .tooltip(tip(analyze, &AnalyzeReport))
            .disabled(busy || empty)
            .on_click(run(false));
        // Once there is a result, writing it is the main step.
        if !analyzed {
            analyze = analyze.primary();
        }
        let quick = Button::new("report-quick")
            .label("Khớp nhanh")
            .tooltip(tip(
                "Không dùng AI: khớp các dòng với những việc bạn đã ghi trước đây",
                &QuickMatch,
            ))
            .disabled(busy || empty)
            .on_click(run(true));
        let chat = Button::new("report-chat")
            .label("Lấy từ Google Chat")
            .disabled(busy)
            .on_click(cx.listener(|this, _, window, cx| this.import(None, Then::Add, window, cx)));
        let discard = Button::new("report-discard")
            .ghost()
            .label("Bỏ kết quả")
            .disabled(busy)
            .on_click(cx.listener(|this, _, _, cx| {
                this.model.update(cx, |m, cx| m.discard(cx));
            }));
        h_flex()
            .flex_wrap()
            .gap_2()
            .child(analyze)
            .child(quick)
            .child(chat)
            .when(analyzed, |tools| tools.child(discard))
            .into_any_element()
    }

    /// How it works, and what would make it work better.
    fn hints(&self, settings: &Settings, cx: &mut Context<Self>) -> AnyElement {
        let report = self.model.read(cx);
        let quota = hours_text(settings.hours_per_day);
        let how = format!(
            "Dán báo cáo tuần hoặc các báo cáo ngày. AI đọc Redmine (chỉ đọc) để tìm task cha, rồi app chia giờ cho đủ {quota} mỗi ngày. Việc đã log sẽ được bỏ qua. Khớp nhanh không cần AI, dùng các việc bạn đã ghi trước đây."
        );
        let muted = cx.theme().muted_foreground;
        let profile = "Nên chạy “Phân tích cấu trúc Redmine” trong Cài đặt trước để AI tìm task cha chính xác hơn.";
        v_flex()
            .gap_1()
            .when(
                report.day.is_none() && report.draft.view().is_none(),
                |hints| hints.child(div().text_sm().text_color(muted).child(how)),
            )
            .when(!report.has_profile, |hints| {
                let open = Button::new("report-open-settings")
                    .ghost()
                    .small()
                    .label("Mở cài đặt")
                    .on_click(|_, _, cx| cx.dispatch_action(&OpenSettings));
                hints.child(
                    h_flex()
                        .flex_wrap()
                        .gap_1()
                        .child(note("report-profile-hint", profile, Tone::Muted, cx))
                        .child(open),
                )
            })
            .into_any_element()
    }

    pub(super) fn composer(&self, settings: &Settings, cx: &mut Context<Self>) -> AnyElement {
        let busy = self.busy(cx);
        let (tools, hints) = (self.tools(cx), self.hints(settings, cx));
        let report = self.model.read(cx);
        let cancel = cx.listener(|this, _: &ClickEvent, _, cx| {
            this.model.update(cx, |m, cx| m.cancel(cx));
        });
        let run = report.run.as_ref();
        let progress = run.map(|run| ai_log("report", run, &report.log, cancel, cx));
        let mut notes = Vec::new();
        if self.filling {
            let text = "Đang lấy tin Google Chat của các ngày thiếu giờ…";
            notes.push(note("report-filling", text, Tone::Muted, cx).into_any_element());
        }
        if !self.uncovered.is_empty() {
            let days: Vec<_> = self.uncovered.iter().map(|d| fmt::day_short(*d)).collect();
            let text = format!(
                "Không có tin nhắn cho {}: nhập báo cáo các ngày này vào ô trên, hoặc ghi trên Lịch tháng.",
                days.join(", ")
            );
            notes.push(note("report-uncovered", text, Tone::Warn, cx).into_any_element());
        }
        let said = [
            ("report-note", &self.note, Tone::Muted),
            ("report-error", &report.error, Tone::Bad),
            ("report-written", &report.done, Tone::Good),
        ];
        for (id, text, tone) in said {
            if let Some(text) = text {
                notes.push(note(id, text.clone(), tone, cx).into_any_element());
            }
        }
        let typed = report.draft.text.clone();
        let field = Textarea::new(&self.text).disabled(busy).flex_grow(1.);
        // Alone on the page it takes the height that is left.
        let alone = report.day.is_none() && report.draft.view().is_none();
        v_flex()
            .flex_shrink_0()
            .when(alone, |form| form.flex_grow(1.))
            .gap_2()
            .child(hints)
            .child(
                v_flex()
                    .flex_grow(1.)
                    .key_context("ReportText")
                    .child(tall_text_box("report-text", &self.text, typed, field)),
            )
            .child(tools)
            .children(progress)
            .children(notes)
            .into_any_element()
    }
}
