//! The chosen day: its hours, what is already on Redmine, and what can still be done.

mod entry;
mod forms;
mod rename;

use std::collections::HashMap;

use chrono::NaiveDate;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use logtime_core::calendar::{DayStatus, DaySummary};
use logtime_core::recurring::due;
use logtime_service::draft::{recurring_plan, subject_of};

use self::forms::Forms;
pub use self::forms::Mode;
use self::rename::RenameForm;
use crate::fmt;
use crate::model::calendar::{Calendar, Load};
use crate::model::leave::Leave;
use crate::model::{self, SettingsSaved, Written};
use crate::motion::enter;
use crate::widgets::{Tone, note, quota_rail, section};

/// Leave makes no sense on these days.
fn is_off(day: &DaySummary) -> bool {
    matches!(day.status, DayStatus::Weekend | DayStatus::Holiday)
}

pub struct DayPanel {
    model: Entity<Calendar>,
    leave: Entity<Leave>,
    forms: HashMap<NaiveDate, Forms>,
    /// The logtime whose task is being renamed.
    renaming: Option<(Entity<RenameForm>, Subscription)>,
    /// The Redmine the forms were filled in for.
    url: String,
    /// The first action of a day with room.
    pub focus: FocusHandle,
    _subs: Vec<Subscription>,
}

impl DayPanel {
    pub fn new(
        model: Entity<Calendar>,
        leave: Entity<Leave>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let subs = vec![
            cx.observe(&model, |_, _, cx| cx.notify()),
            cx.observe_global::<SettingsSaved>(|this, cx| {
                let url = model::service(cx).settings().redmine_url;
                if this.url != url {
                    this.url = url;
                    this.forms.clear();
                    this.renaming = None;
                }
                for (report, _) in this.forms.values().filter_map(|f| f.report.as_ref()) {
                    report.update(cx, |report, cx| report.refresh(cx));
                }
                cx.notify();
            }),
        ];
        let mut subs = subs;
        subs.push(cx.observe_global::<Written>(|this, cx| this.forget_written(cx)));
        cx.on_release(|this, cx| this.keep(cx)).detach();
        let mut this = Self {
            model,
            leave,
            forms: HashMap::new(),
            renaming: None,
            focus: cx.focus_handle(),
            url: model::service(cx).settings().redmine_url,
            _subs: subs,
        };
        this.restore(window, cx);
        this
    }

    /// The recurring work this day still lacks, as one write.
    fn recurring_button(&self, day: &DaySummary, cx: &mut Context<Self>) -> Option<Button> {
        let settings = model::service(cx).settings();
        let logged = day.entries.iter().filter_map(|e| e.issue.as_ref());
        let logged: Vec<_> = logged.map(|issue| (day.date, issue.id)).collect();
        let due = due(
            &settings,
            &[(day.date, settings.hours_per_day - day.hours)],
            &logged,
        );
        let total = fmt::hours(due.iter().map(|e| e.hours).sum());
        let label = match due.as_slice() {
            [] => return None,
            [only] => format!("Ghi {} ({total})", subject_of(&only.label)),
            many => format!("Ghi {} việc lặp lại ({total})", many.len()),
        };
        let date = day.date;
        let button = Button::new("day-recurring").small().label(label);
        Some(button.on_click(cx.listener(move |this, _, window, cx| {
            let plan = recurring_plan(&due, &model::service(cx).settings());
            this.confirm(date, plan, window, cx);
        })))
    }

    fn actions(&self, day: &DaySummary, cx: &mut Context<Self>) -> AnyElement {
        let date = day.date;
        let recurring = self.recurring_button(day, cx);
        let off = is_off(day);
        let form_day = day.clone();
        v_flex()
            .flex_shrink_0()
            .gap_1()
            .child(
                Button::new("day-report")
                    .primary()
                    .small()
                    .track_focus(&self.focus)
                    .label("Nhập báo cáo ngày này")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_report(date, window, cx);
                    })),
            )
            .child(
                Button::new("day-add")
                    .small()
                    .label("Ghi logtime vào issue")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_entry(&form_day, window, cx);
                    })),
            )
            .children(recurring)
            .when(!off, |actions| {
                let leave = Button::new("day-leave").small().label("Xin nghỉ ngày này");
                actions.child(leave.on_click(cx.listener(move |this, _, window, cx| {
                    this.open_leave(date, window, cx);
                })))
            })
            .into_any_element()
    }

    /// The open form, or the ways to open one.
    fn work(&self, day: &DaySummary, cx: &mut Context<Self>) -> AnyElement {
        let date = day.date;
        let forms = self.forms.get(&date);
        let block = |title: &'static str, body: AnyElement| {
            v_flex()
                .flex_shrink_0()
                .gap_2()
                .child(section(title))
                .child(body)
        };
        match forms.map(|f| (f.mode, f)) {
            Some((
                Mode::Report,
                Forms {
                    report: Some((_, page)),
                    ..
                },
            )) => {
                let close = Button::new("day-report-close")
                    .ghost()
                    .small()
                    .label("Đóng")
                    .on_click(cx.listener(move |this, _, _, cx| this.close_report(date, cx)));
                block("Báo cáo ngày này", page.clone().into_any_element())
                    .child(h_flex().child(close))
                    .into_any_element()
            }
            Some((
                Mode::Leave,
                Forms {
                    leave: Some(form), ..
                },
            )) => block("Xin nghỉ ngày này", form.clone().into_any_element()).into_any_element(),
            Some((
                Mode::Add,
                Forms {
                    entry: Some(form), ..
                },
            )) => {
                block("Ghi logtime vào issue", form.clone().into_any_element()).into_any_element()
            }
            _ => self.actions(day, cx),
        }
    }

    fn day(&self, day: &DaySummary, cx: &mut Context<Self>) -> impl IntoElement {
        let hours_per_day = model::service(cx).settings().hours_per_day;
        let title = fmt::day_long(day.date);
        let remaining = (hours_per_day - day.hours).max(0.0);
        // Work can only be added while the day has room.
        let full = day.hours + 1e-6 >= hours_per_day;
        let mode = self.forms.get(&day.date).map_or(Mode::Idle, |f| f.mode);
        let work = (!full).then(|| {
            let work = div().flex_shrink_0().child(self.work(day, cx));
            enter(("day-work", mode as usize), work)
        });
        let said = self.forms.get(&day.date).and_then(|f| f.said.clone());
        let said = said.map(|text| note("day-said", text, Tone::Good, cx));
        let muted = cx.theme().muted_foreground;
        let numbers = h_flex()
            .gap_2()
            .child(format!(
                "{} / {}",
                fmt::hours(day.hours),
                fmt::hours(hours_per_day)
            ))
            .when(remaining > 0.0 && !is_off(day), |d| {
                d.child(
                    div()
                        .text_color(muted)
                        .child(format!("còn trống {}", fmt::hours(remaining))),
                )
            });
        let head = v_flex()
            .flex_shrink_0()
            .gap_1()
            .child(
                div()
                    .id("day-title")
                    .test_support()
                    .aria_label(title.clone())
                    .text_lg()
                    .font_weight(FontWeight::BOLD)
                    .child(title),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(fmt::status_color(day.status).color(cx))
                    .child(fmt::status_label(day.status)),
            )
            .child(numbers)
            .child(quota_rail("day", day.hours, 0.0, hours_per_day, cx));
        let empty = if full {
            "Chưa có logtime ngày này."
        } else {
            "Chưa có logtime ngày này. Bấm Nhập báo cáo ngày này hoặc Ghi logtime vào issue để thêm."
        };
        let entries = if day.entries.is_empty() {
            div()
                .id("day-empty")
                .test_support()
                .text_sm()
                .text_color(muted)
                .aria_label(empty)
                .child(empty)
                .into_any_element()
        } else {
            let cards: Vec<_> = day.entries.iter().map(|e| self.entry(e, cx)).collect();
            v_flex().gap_2().children(cards).into_any_element()
        };
        v_flex()
            .size_full()
            .min_h_0()
            .overflow_y_scrollbar()
            .gap_3()
            .child(head)
            .children(said)
            .children(work)
            .child(section("Đã log trên Redmine"))
            .child(entries)
    }
}

impl Render for DayPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let model = self.model.read(cx);
        let day = match &model.load {
            Load::Ready(_) => model.selected_day().cloned(),
            _ => None,
        };
        let open = day.as_ref().and_then(|d| self.forms.get(&d.date));
        let open = open.is_some_and(|f| f.mode != Mode::Idle);
        // A form needs more room than the list of what is logged.
        let width = match (crate::calendar::is_compact(window), open) {
            (true, false) => px(220.),
            (true, true) => px(320.),
            (false, false) => px(280.),
            (false, true) => px(400.),
        };
        let body = match &day {
            Some(day) => enter(
                SharedString::from(format!("day-{}", day.date)),
                div().size_full().min_h_0().child(self.day(day, cx)),
            ),
            None => div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child("Chọn một ngày trên lịch để xem và ghi logtime.")
                .into_any_element(),
        };
        v_flex()
            .id("day-panel")
            .test_support()
            .w(width)
            .flex_shrink_0()
            .min_h_0()
            .p_3()
            .rounded(cx.theme().radius_lg)
            .border_1()
            .border_color(cx.theme().border)
            .child(body)
    }
}
