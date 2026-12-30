//! The result by day, and the button that writes it.

use gpui_kit::base::{Disableable as _, TestSupportExt as _};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use logtime_core::Settings;
use logtime_service::draft::{DayState, DayView, hours_text};

use super::{ReportPage, notes};
use crate::fmt;
use crate::motion::enter;
use crate::theme::Status;
use crate::widgets::{Tone, card, note, quota_rail, section};

impl ReportPage {
    /// Warnings of a day, then the work left out of it as already logged.
    fn day_notes(&self, day: &DayView, cx: &App) -> String {
        let view = self.model.read(cx).draft.view();
        let tasks = view.into_iter().flat_map(|v| &v.tasks);
        let known = tasks
            .filter(|t| !t.task.days.is_empty())
            .flat_map(|t| t.duplicates.iter().map(move |d| (t, d)))
            .filter(|(_, d)| d.date == day.date)
            .map(|(t, d)| format!("Bỏ qua “{}”: {}", t.task.text, d.reason));
        let all: Vec<String> = day.warnings.iter().cloned().chain(known).collect();
        all.join("\n")
    }

    fn day_group(
        &mut self,
        day: DayView,
        quota: f64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let lines = self.lines(&day, cx);
        let lines: Vec<AnyElement> = lines
            .into_iter()
            .map(|line| self.line(line, window, cx))
            .collect();
        let notes = self.day_notes(&day, cx);
        let muted = cx.theme().muted_foreground;
        let status = match day.state {
            DayState::Over => Status::Over,
            DayState::Full => Status::Full,
            DayState::Short if day.workday => Status::Partial,
            DayState::Short => Status::Off,
        };
        let total = hours_text(day.existing + day.planned);
        let total = format!("{total} / {}", hours_text(quota));
        let id = |part: &str| SharedString::from(format!("{part}-{}", day.date));
        let head = h_flex()
            .gap_2()
            .justify_between()
            .child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .child(fmt::day_long(day.date)),
            )
            .child(
                div()
                    .id(id("day-total"))
                    .test_support()
                    .aria_label(total.clone())
                    .text_color(status.color(cx))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(total),
            );
        let group = card(cx)
            .child(head)
            .child(quota_rail(day.date, day.existing, day.planned, quota, cx))
            .when(day.existing > 0.0, |group| {
                let logged = hours_text(day.existing);
                let text = format!("Đã log trước đó trên Redmine: {logged}");
                group.child(div().text_sm().text_color(muted).child(text))
            })
            .children(lines)
            .when(!notes.is_empty(), |group| {
                group.child(note(id("day-notes"), notes, Tone::Warn, cx))
            });
        enter(id("day-group"), group)
    }

    /// "Theo ngày", with the ways to tick many lines at once.
    fn result_head(&self, days: usize, cx: &mut Context<Self>) -> AnyElement {
        let busy = self.busy(cx);
        let draft = &self.model.read(cx).draft;
        let parentless = draft.parentless_count();
        let ids = draft.all_ids();
        let all_on = draft.all_ticked();
        let title = match days {
            0 | 1 => "Việc trong báo cáo".to_string(),
            n => format!("Theo ngày ({n} ngày)"),
        };
        let drop = Button::new("report-drop-parentless")
            .ghost()
            .small()
            .label(format!("Bỏ chọn {parentless} việc chưa có task cha"))
            .tooltip("Giữ nguyên giờ của các việc còn lại; chạy lại phân tích sau khi có task cha để bù phần giờ thiếu.")
            .disabled(busy)
            .on_click(cx.listener(|this, _, _, cx| {
                this.model
                    .update(cx, |m, cx| m.edit(|d| d.drop_parentless(), cx));
            }));
        let all = Button::new("report-all")
            .ghost()
            .small()
            .label(if all_on {
                "Bỏ chọn tất cả"
            } else {
                "Chọn tất cả"
            })
            .disabled(busy);
        let several = ids.len() > 1;
        let all = all.on_click(cx.listener(move |this, _, _, cx| {
            this.model
                .update(cx, |m, cx| m.edit(|d| d.set_on(&ids, !all_on), cx));
        }));
        h_flex()
            .flex_wrap()
            .gap_2()
            .child(div().flex_1().child(section(title)))
            .when(parentless > 0, |head| head.child(drop))
            .when(several, |head| head.child(all))
            .into_any_element()
    }

    pub(super) fn write_button(&self, cx: &mut Context<Self>) -> AnyElement {
        let report = self.model.read(cx);
        let blocker = report.blocker(cx);
        let looking = report.fields.read(cx).loading;
        let fields = report.fields.read(cx).note(false, cx);
        let label = if report.preparing {
            "Đang chuẩn bị…".to_string()
        } else {
            let (count, total) = (report.draft.count(), report.draft.total_hours());
            format!("Ghi {count} logtime ({}) lên Redmine", hours_text(total))
        };
        let fresh = &report.fresh;
        let changed = fresh.changed.then(|| {
            let text = "Giờ trên Redmine đã đổi từ lúc phân tích nên số giờ sẽ ghi được tính lại. Xem lại trước khi ghi.";
            note("report-rechecked", text, Tone::Warn, cx)
        });
        let stale = fresh.stale.then(|| {
            let text = "Chưa đọc lại được giờ trên Redmine, số giờ đã log có thể cũ.";
            let again = Button::new("report-recheck")
                .small()
                .label("Thử lại")
                .disabled(fresh.reading || report.preparing)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.model.update(cx, |m, cx| m.recheck(cx));
                }));
            h_flex()
                .flex_wrap()
                .gap_2()
                .child(note("report-stale", text, Tone::Warn, cx))
                .child(again)
        });
        let locked = blocker.is_some() || looking || report.preparing || self.busy(cx);
        let write = Button::new("report-write")
            .primary()
            .track_focus(&self.write_focus)
            .label(label)
            .disabled(locked)
            .on_click(cx.listener(|this, _, _, cx| {
                this.model.update(cx, |m, cx| m.prepare(cx));
            }));
        v_flex()
            .flex_shrink_0()
            .gap_2()
            .children(fields)
            .children(changed)
            .children(stale)
            .children(blocker.map(|why| note("report-blocker", why, Tone::Bad, cx)))
            .child(h_flex().child(write))
            .into_any_element()
    }

    /// Everything under the composer once there is an analysis, but the button.
    pub(super) fn result(
        &mut self,
        settings: &Settings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let report = self.model.read(cx);
        let view = report.draft.view()?;
        let missing = notes::missing(view, cx);
        let questions = notes::questions(view, cx);
        let skipped = notes::skipped(view, cx);
        let mut summary = report.draft.summary_line();
        if report.fresh.reading {
            summary += " Đang đọc lại giờ trên Redmine…";
        }
        let days = report.draft.days(settings);
        let head = self.result_head(days.len(), cx);
        let quota = settings.hours_per_day;
        let groups: Vec<AnyElement> = days
            .into_iter()
            .map(|day| self.day_group(day, quota, window, cx))
            .collect();
        let result = v_flex()
            .flex_shrink_0()
            .gap_3()
            .child(note("report-summary", summary, Tone::Plain, cx))
            .children(missing)
            .children(questions)
            .child(head)
            .children(groups)
            .children(skipped);
        Some(result.into_any_element())
    }
}
