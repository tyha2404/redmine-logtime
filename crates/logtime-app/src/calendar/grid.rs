//! The month grid: a cell per day, a total per week.

use chrono::{Datelike as _, NaiveDate, TimeDelta};
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use logtime_core::calendar::{DayStatus, DaySummary, MonthSummary, WeekTotal};

use super::CalendarPage;
use crate::fmt;
use crate::model::calendar::today;
use crate::motion::grow;
use crate::theme::Status;

const WEEKDAYS: [&str; 7] = ["T2", "T3", "T4", "T5", "T6", "T7", "CN"];

fn week_column() -> Div {
    v_flex()
        .w(px(64.))
        .flex_shrink_0()
        .items_end()
        .justify_center()
}

impl CalendarPage {
    fn day_cell(
        &self,
        day: &DaySummary,
        hours_per_day: f64,
        selected: NaiveDate,
        compact: bool,
        ring: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let date = day.date;
        let status = fmt::status_label(day.status);
        let tone = fmt::status_color(day.status);
        let color = tone.color(cx);
        // Like a glass: the hours fill the cell from the bottom, under a line at their level.
        let share = (day.hours / hours_per_day.max(0.25)).clamp(0., 1.) as f32;
        let id = date
            .format("%Y%m%d")
            .to_string()
            .parse::<usize>()
            .unwrap_or_default();
        // Hours or words always go with the colour; a small cell keeps the hours.
        let shown = (compact || day.hours > 0.0).then(|| fmt::hours(day.hours));
        let tag = (compact && day.status == DayStatus::Holiday).then_some("Lễ");
        let words = (!compact).then(|| status.to_string());
        let note: Vec<String> = tag
            .map(str::to_string)
            .into_iter()
            .chain(shown.clone())
            .chain(words)
            .collect();
        let theme = cx.theme();
        let inner = theme.radius - px(1.);
        let shade = tone.fill(cx);
        let fill = (share > 0.).then(|| {
            grow(("day-level", id), share, move |share| {
                div()
                    .id(("day-fill", id))
                    .test_support()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .h(relative(share))
                    .bg(shade)
                    .rounded_b(inner)
                    .map(|fill| match share {
                        1.0.. => fill.rounded_t(inner),
                        _ => fill.border_t_2().border_color(color),
                    })
                    .into_any_element()
            })
            .nth_day(date.day0())
        });
        let line = h_flex()
            .id(("day-note", id))
            .test_support()
            .aria_label(note.join(" "))
            .gap_1()
            .text_xs()
            .text_color(color)
            .children(tag.map(|tag| div().child(tag)))
            .children(shown.map(|hours| div().font_weight(FontWeight::SEMIBOLD).child(hours)))
            .when(!compact, |line| {
                line.child(div().min_w_0().truncate().child(status))
            });
        v_flex()
            .id(("day", id))
            .test_support()
            .aria_label(format!(
                "Ngày {}: {}, {status}",
                date.day(),
                fmt::hours(day.hours)
            ))
            .aria_selected(date == selected)
            .flex_1()
            .min_w_0()
            .min_h_0()
            .relative()
            .when(day.status == DayStatus::Missing, |cell| {
                cell.bg(color.opacity(0.07))
            })
            .when(compact, |cell| cell.flex_row().items_center())
            .px_1()
            .when(!compact, |cell| cell.py_1())
            .overflow_hidden()
            .justify_between()
            .rounded(theme.radius)
            .border_1()
            .border_color(match (date == selected, ring) {
                (true, true) => theme.ring,
                (true, false) => theme.primary,
                (false, _) => theme.border,
            })
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, window, cx| {
                this.grid_focus.focus(window, cx);
                this.model.update(cx, |m, cx| m.select(date, cx));
            }))
            .children(fill)
            .child(
                div()
                    .text_sm()
                    .when(date == today(), |d| {
                        d.font_weight(FontWeight::BOLD).text_color(theme.primary)
                    })
                    .child(date.day().to_string()),
            )
            .child(line)
    }

    fn week_total(&self, index: usize, week: WeekTotal, cx: &App) -> impl IntoElement {
        let tone = if week.short {
            Status::Partial
        } else {
            Status::Off
        };
        week_column()
            .id(("week", index))
            .test_support()
            .aria_label(format!(
                "Tuần: {} trên {}",
                fmt::hours(week.logged),
                fmt::hours(week.expected)
            ))
            .text_xs()
            .child(
                div()
                    .text_color(tone.color(cx))
                    .child(fmt::hours(week.logged)),
            )
            .child(
                div()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!("/ {}", fmt::hours(week.expected))),
            )
    }

    /// Arrows move the chosen day, across months too; Enter goes to its panel.
    fn grid_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.modifiers.modified() {
            return;
        }
        let days = match event.keystroke.key.as_str() {
            "left" => -1,
            "right" => 1,
            "up" => -7,
            "down" => 7,
            "enter" => {
                cx.stop_propagation();
                return self.panel.read(cx).focus.clone().focus(window, cx);
            }
            _ => return,
        };
        cx.stop_propagation();
        self.model.update(cx, |m, cx| {
            m.select(m.selected + TimeDelta::days(days), cx);
        });
    }

    pub(super) fn grid(
        &self,
        summary: &MonthSummary,
        hours_per_day: f64,
        compact: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        // White while the arrows move the days.
        let ring = self.grid_focus.is_focused(window);
        let selected = self.model.read(cx).selected;
        let leading = summary
            .days
            .first()
            .map_or(0, |d| d.date.weekday().num_days_from_monday() as usize);
        let mut cells: Vec<Option<&DaySummary>> = std::iter::repeat_n(None, leading)
            .chain(summary.days.iter().map(Some))
            .collect();
        cells.resize(cells.len().div_ceil(7) * 7, None);
        let muted = cx.theme().muted_foreground;
        let mut rows = Vec::new();
        for (index, (week, days)) in summary
            .weeks(hours_per_day)
            .into_iter()
            .zip(cells.chunks(7))
            .enumerate()
        {
            let mut row = h_flex().flex_1().min_h_0().gap_1().items_stretch();
            // Every column is the same bare slot: a cell's padding and border must not widen it.
            for cell in days {
                let slot = div().flex().flex_1().min_w_0().min_h_0();
                row = row.child(match cell {
                    Some(day) => {
                        slot.child(self.day_cell(day, hours_per_day, selected, compact, ring, cx))
                    }
                    None => slot,
                });
            }
            rows.push(row.child(self.week_total(index, week, cx)));
        }
        v_flex()
            .id("month-grid")
            .key_context("Grid")
            .track_focus(&self.grid_focus)
            .on_key_down(cx.listener(Self::grid_key))
            .flex_1()
            .min_h_0()
            .gap_1()
            .child(
                h_flex()
                    .flex_shrink_0()
                    .gap_1()
                    .text_xs()
                    .text_color(muted)
                    .children(WEEKDAYS.map(|w| div().flex_1().child(w)))
                    .child(week_column().child("Tuần")),
            )
            .children(rows)
    }
}
