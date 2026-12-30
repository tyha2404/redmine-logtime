//! The month at a glance: logged, missing, leave and the days still to come.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use logtime_core::calendar::MonthSummary;

use super::CalendarPage;
use crate::fmt;

fn stat(
    id: &'static str,
    label: &'static str,
    value: String,
    compact: bool,
    cx: &App,
) -> Stateful<Div> {
    v_flex()
        .id(id)
        .aria_label(format!("{label} {value}"))
        .flex_grow(1.)
        .px(if compact { px(6.) } else { px(12.) })
        .py_1()
        .rounded(cx.theme().radius)
        .bg(cx.theme().muted)
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(label),
        )
        .child(
            div()
                .when(compact, |v| v.text_xs())
                .font_weight(FontWeight::SEMIBOLD)
                .child(value),
        )
}

impl CalendarPage {
    pub(super) fn stats(
        &self,
        summary: &MonthSummary,
        hours_per_day: f64,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let logged = format!(
            "{} / {}",
            fmt::hours(summary.total_hours),
            fmt::hours(summary.expected_hours)
        );
        let first_short = summary.first_short_day();
        let (missing_label, missing) = match first_short {
            Some(_) => (
                "Còn thiếu",
                format!(
                    "{} · {} ngày",
                    fmt::hours(summary.missing_hours),
                    summary.missing_days
                ),
            ),
            None => ("Tính đến hôm nay", "Đủ giờ".to_string()),
        };
        let leave = format!(
            "{} ngày",
            fmt::hours(summary.leave_hours() / hours_per_day).trim_end_matches('h')
        );
        // The missing hours lead to the first day that lacks them.
        let jump = stat("stat-missing", missing_label, missing, compact, cx).when_some(
            first_short,
            |stat, date| {
                stat.cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.model.update(cx, |m, cx| m.select(date, cx));
                    }))
            },
        );
        let ahead = format!("{} ngày làm việc", summary.days_ahead());
        h_flex()
            .flex_shrink_0()
            .flex_wrap()
            .gap(if compact { px(4.) } else { px(8.) })
            .child(stat("stat-logged", "Đã log", logged, compact, cx).test_support())
            .child(jump.test_support())
            .child(stat("stat-leave", "Nghỉ phép", leave, compact, cx).test_support())
            .child(stat("stat-ahead", "Còn lại", ahead, compact, cx).test_support())
    }
}
