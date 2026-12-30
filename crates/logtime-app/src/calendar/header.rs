//! The title with month navigation and the month picker.

use chrono::{Datelike as _, NaiveDate};
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, Selectable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::*;

use super::CalendarPage;
use crate::menus::tip;
use crate::motion::enter;
use crate::widgets::icon_button;
use crate::{GoToday, NextMonth, PreviousMonth};

impl CalendarPage {
    pub(super) fn header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let month = self.model.read(cx).month;
        let title = format!("Tháng {}, {}", month.month(), month.year());
        let open_picker = cx.listener(|this, _, _, cx| {
            let year = this.model.read(cx).month.year();
            this.picking = this.picking.is_none().then_some(year);
            cx.notify();
        });
        let previous = icon_button("month-prev", "codicons/chevron-left.svg", "Tháng trước")
            .tooltip(tip("Tháng trước", &PreviousMonth))
            .on_click(cx.listener(|this, _, _, cx| this.shift(-1, cx)));
        let next = icon_button("month-next", "codicons/chevron-right.svg", "Tháng sau")
            .tooltip(tip("Tháng sau", &NextMonth))
            .on_click(cx.listener(|this, _, _, cx| this.shift(1, cx)));
        let now = Button::new("today")
            .label("Hôm nay")
            .small()
            .tooltip(tip("Hôm nay", &GoToday))
            .on_click(cx.listener(|this, _, _, cx| this.go_today(cx)));
        let refresh = icon_button("refresh", "codicons/refresh.svg", "Làm mới")
            .on_click(cx.listener(|this, _, _, cx| this.model.update(cx, |m, cx| m.reload(cx))));
        let title = div()
            .id("month-title")
            .test_support()
            .aria_label(title.clone())
            .child(
                Button::new("month-title-button")
                    .label(title)
                    .small()
                    .on_click(open_picker),
            );
        h_flex()
            .flex_shrink_0()
            .flex_wrap()
            .gap_2()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_2xl()
                    .font_weight(FontWeight::BOLD)
                    .child("Lịch tháng"),
            )
            .child(
                h_flex()
                    .gap_1()
                    .items_center()
                    .child(previous)
                    .child(title)
                    .child(next)
                    .child(now)
                    .child(refresh),
            )
    }

    /// Twelve months of a year, under the header.
    pub(super) fn month_picker(&self, year: i32, cx: &mut Context<Self>) -> impl IntoElement {
        let shown = self.model.read(cx).month;
        let step = |id, icon, label, by: i32, cx: &mut Context<Self>| {
            icon_button(id, icon, label).on_click(cx.listener(move |this, _, _, cx| {
                this.picking = this.picking.map(|y| y + by);
                cx.notify();
            }))
        };
        let mut months = Vec::new();
        for month in 1..=12u32 {
            let pick = cx.listener(move |this, _, _, cx| {
                this.picking = None;
                if let Some(first) = NaiveDate::from_ymd_opt(year, month, 1) {
                    this.model.update(cx, |m, cx| m.select(first, cx));
                }
                cx.notify();
            });
            months.push(
                Button::new(("month-pick", month as usize))
                    .label(format!("Th {month}"))
                    .small()
                    .selected(shown.year() == year && shown.month() == month)
                    .on_click(pick),
            );
        }
        let picker = v_flex()
            .flex_shrink_0()
            .gap_1()
            .p_2()
            .border_1()
            .border_color(cx.theme().border)
            .rounded(cx.theme().radius_lg)
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(step(
                        "year-prev",
                        "codicons/chevron-left.svg",
                        "Năm trước",
                        -1,
                        cx,
                    ))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(year.to_string()),
                    )
                    .child(step(
                        "year-next",
                        "codicons/chevron-right.svg",
                        "Năm sau",
                        1,
                        cx,
                    )),
            )
            .child(h_flex().flex_wrap().gap_1().children(months));
        enter("month-picker", picker)
    }
}
