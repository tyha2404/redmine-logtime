//! "Lịch tháng": the month grid with its totals, and the panel of the chosen day.

mod actions;
mod grid;
mod header;
mod stats;

use chrono::NaiveDate;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::day_panel::DayPanel;
use crate::model::calendar::{Calendar, Load, today};
use crate::model::leave::Leave;
use crate::motion::breathe;
use crate::{GoToday, NextMonth, OpenSettings, PreviousMonth};

/// Report these short days in one go, on the report page.
pub struct Fill(pub Vec<NaiveDate>);

impl EventEmitter<Fill> for CalendarPage {}

/// Below this the cells hold one line and the side panel narrows.
pub(crate) fn is_compact(window: &Window) -> bool {
    let size = window.viewport_size();
    size.width < px(1000.) || size.height < px(640.)
}

pub struct CalendarPage {
    model: Entity<Calendar>,
    panel: Entity<DayPanel>,
    pub focus: FocusHandle,
    /// The month grid: its arrows move by days.
    grid_focus: FocusHandle,
    /// The year shown by the month picker, while it is open.
    picking: Option<i32>,
    _subs: Vec<Subscription>,
}

impl CalendarPage {
    pub fn new(
        model: Entity<Calendar>,
        leave: Entity<Leave>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let panel = cx.new(|cx| DayPanel::new(model.clone(), leave, window, cx));
        let subs = vec![cx.observe(&model, |_, _, cx| cx.notify())];
        Self {
            model,
            panel,
            focus: cx.focus_handle(),
            grid_focus: cx.focus_handle().tab_stop(true),
            picking: None,
            _subs: subs,
        }
    }

    /// Opens the report of the chosen day; see `DayPanel::report_day`.
    pub fn report_day(&mut self, quick: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.panel
            .update(cx, |panel, cx| panel.report_day(quick, window, cx));
    }

    fn shift(&mut self, months: i32, cx: &mut Context<Self>) {
        self.model.update(cx, |m, cx| m.shift(months, cx));
    }

    fn go_today(&mut self, cx: &mut Context<Self>) {
        self.picking = None;
        self.model.update(cx, |m, cx| m.select(today(), cx));
    }

    fn body(&self, compact: bool, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let hours_per_day = crate::model::service(cx).settings().hours_per_day;
        let model = self.model.clone();
        match &model.read(cx).load {
            Load::Loading => breathe(
                "calendar-breath",
                v_flex()
                    .id("calendar-loading")
                    .test_support()
                    .flex_1()
                    .gap_2()
                    .children((0..5).map(|_| {
                        div()
                            .flex_1()
                            .w_full()
                            .rounded(cx.theme().radius)
                            .bg(cx.theme().muted)
                    })),
            ),
            Load::Failed(message) => v_flex()
                .id("calendar-error")
                .test_support()
                .aria_label(message.clone())
                .flex_1()
                .items_center()
                .justify_center()
                .gap_3()
                .child(div().text_sm().child(message.clone()))
                .child(
                    Button::new("calendar-retry")
                        .label("Thử lại")
                        .small()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.model.update(cx, |m, cx| m.reload(cx))
                        })),
                )
                .child(
                    Button::new("calendar-open-settings")
                        .label("Mở cài đặt")
                        .small()
                        .on_click(|_, _, cx| cx.dispatch_action(&OpenSettings)),
                )
                .into_any_element(),
            Load::Ready(summary) => {
                let summary = summary.clone();
                let hint =
                    "Tháng này chưa có logtime. Chọn một ngày rồi nhập báo cáo hoặc ghi vào issue.";
                v_flex()
                    .flex_1()
                    .min_h_0()
                    .gap_2()
                    .child(self.stats(&summary, hours_per_day, compact, cx))
                    .when(summary.total_hours == 0.0, |v| {
                        v.child(
                            div()
                                .id("month-empty")
                                .test_support()
                                .aria_label(hint)
                                .flex_shrink_0()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child(hint),
                        )
                    })
                    .child(self.grid(&summary, hours_per_day, compact, window, cx))
                    .children(self.month_actions(&summary, cx))
                    .into_any_element()
            }
        }
    }
}

impl Render for CalendarPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let compact = is_compact(window);
        h_flex()
            .id("page-calendar")
            .test_support()
            .key_context("Calendar")
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &PreviousMonth, _, cx| this.shift(-1, cx)))
            .on_action(cx.listener(|this, _: &NextMonth, _, cx| this.shift(1, cx)))
            .on_action(cx.listener(|this, _: &GoToday, _, cx| this.go_today(cx)))
            .size_full()
            .min_h_0()
            .items_stretch()
            .gap_3()
            .p_3()
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .gap_2()
                    .child(self.header(cx))
                    .children(self.picking.map(|year| self.month_picker(year, cx)))
                    .child(self.body(compact, window, cx)),
            )
            .child(self.panel.clone())
    }
}
