//! A range of days: quick ranges, or two clicks on a month.

use chrono::{Datelike as _, Days, Months, NaiveDate};
use gpui_kit::base::{Disableable as _, TestSupportExt as _};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, Selectable as _, Sizable as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::fmt;
use crate::model::calendar::today;
use crate::motion::enter;
use crate::widgets::{Tone, icon_button, note};

/// Another range was chosen.
pub struct Changed;

impl EventEmitter<Changed> for DateRange {}

pub struct DateRange {
    pub from: NaiveDate,
    pub to: NaiveDate,
    /// Longest range allowed, in days.
    max_days: i64,
    open: bool,
    /// The first of the month on screen.
    month: NaiveDate,
    /// First click of a range, waiting for the second.
    anchor: Option<NaiveDate>,
}

fn first_of(date: NaiveDate) -> NaiveDate {
    date.with_day(1).expect("every month has a first day")
}

fn months_before(date: NaiveDate, months: u32) -> NaiveDate {
    date.checked_sub_months(Months::new(months)).unwrap_or(date)
}

fn months_after(date: NaiveDate, months: u32) -> NaiveDate {
    date.checked_add_months(Months::new(months)).unwrap_or(date)
}

/// "7 ngày qua" and the like, as they are on `today`.
fn quick_ranges(today: NaiveDate) -> [(&'static str, NaiveDate, NaiveDate); 5] {
    let monday = today - Days::new(today.weekday().num_days_from_monday().into());
    let month = first_of(today);
    [
        ("7 ngày qua", today - Days::new(6), today),
        ("Tuần này", monday, today),
        ("Tuần trước", monday - Days::new(7), monday - Days::new(1)),
        ("Tháng này", month, today),
        ("Tháng trước", months_before(month, 1), month - Days::new(1)),
    ]
}

/// "23/10 – 29/10/2026", with the year once when both ends share it.
fn text(from: NaiveDate, to: NaiveDate) -> String {
    let year = |d: NaiveDate| d.format("%d/%m/%Y").to_string();
    match (from == to, from.year() == to.year()) {
        (true, _) => year(to),
        (_, true) => format!("{} – {}", fmt::day_short(from), year(to)),
        _ => format!("{} – {}", year(from), year(to)),
    }
}

impl DateRange {
    pub fn new(from: NaiveDate, to: NaiveDate, max_days: i64) -> Self {
        Self {
            from,
            to,
            max_days,
            open: false,
            month: first_of(to),
            anchor: None,
        }
    }

    fn toggle(&mut self, cx: &mut Context<Self>) {
        self.open = !self.open;
        self.anchor = None;
        self.month = first_of(self.to);
        cx.notify();
    }

    fn choose(&mut self, from: NaiveDate, to: NaiveDate, cx: &mut Context<Self>) {
        (self.from, self.to) = (from, to);
        self.open = false;
        self.anchor = None;
        cx.emit(Changed);
        cx.notify();
    }

    fn reachable(&self, day: NaiveDate) -> bool {
        let near = |anchor: NaiveDate| (day - anchor).num_days().abs() < self.max_days;
        day <= today() && self.anchor.is_none_or(near)
    }

    fn pick(&mut self, day: NaiveDate, cx: &mut Context<Self>) {
        match self.anchor {
            _ if !self.reachable(day) => {}
            Some(anchor) => self.choose(day.min(anchor), day.max(anchor), cx),
            None => {
                self.anchor = Some(day);
                cx.notify();
            }
        }
    }

    fn day(&self, day: NaiveDate, cx: &mut Context<Self>) -> AnyElement {
        let number = day.format("%Y%m%d").to_string();
        let number: usize = number.parse().unwrap_or_default();
        let (low, high) = self.anchor.map_or((self.from, self.to), |a| (a, a));
        Button::new(("range-day", number))
            .ghost()
            .xsmall()
            .w_full()
            .accessibility_label(day.format("%d/%m/%Y").to_string())
            .label(day.day().to_string())
            .selected(low <= day && day <= high)
            .disabled(!self.reachable(day))
            .on_click(cx.listener(move |this, _, _, cx| this.pick(day, cx)))
            .into_any_element()
    }

    fn month(&self, cx: &mut Context<Self>) -> AnyElement {
        let next = months_after(self.month, 1);
        let lead = self.month.weekday().num_days_from_monday() as usize;
        let days = self.month.iter_days().take_while(|d| *d < next);
        let mut cells: Vec<Option<NaiveDate>> = vec![None; lead];
        cells.extend(days.map(Some));
        cells.resize(cells.len().div_ceil(7) * 7, None);
        let mut rows = Vec::new();
        for week in cells.chunks(7) {
            let slots = week.iter().map(|day| {
                let slot = div().flex_1().min_w_0();
                match day {
                    Some(day) => slot.child(self.day(*day, cx)),
                    None => slot,
                }
            });
            rows.push(h_flex().gap_1().children(slots.collect::<Vec<_>>()));
        }
        let title = format!("Tháng {}, {}", self.month.month(), self.month.year());
        let previous = icon_button("range-previous", "codicons/chevron-left.svg", "Tháng trước")
            .on_click(cx.listener(|this, _, _, cx| {
                this.month = months_before(this.month, 1);
                cx.notify();
            }));
        let following = icon_button("range-next", "codicons/chevron-right.svg", "Tháng sau")
            .disabled(next > today())
            .on_click(cx.listener(|this, _, _, cx| {
                this.month = months_after(this.month, 1);
                cx.notify();
            }));
        let muted = cx.theme().muted_foreground;
        let names = ["T2", "T3", "T4", "T5", "T6", "T7", "CN"];
        let names = names.map(|name| div().flex_1().text_center().child(name));
        v_flex()
            .gap_1()
            .child(
                h_flex()
                    .justify_between()
                    .child(previous)
                    .child(div().text_sm().child(title))
                    .child(following),
            )
            .child(h_flex().gap_1().text_xs().text_color(muted).children(names))
            .children(rows)
            .into_any_element()
    }

    fn panel(&self, cx: &mut Context<Self>) -> AnyElement {
        let quick = quick_ranges(today()).into_iter().enumerate();
        let quick = quick.map(|(n, (label, from, to))| {
            Button::new(SharedString::from(format!("range-quick-{n}")))
                .small()
                .label(label)
                .selected(self.anchor.is_none() && (from, to) == (self.from, self.to))
                .on_click(cx.listener(move |this, _, _, cx| this.choose(from, to, cx)))
        });
        let quick: Vec<_> = quick.collect();
        let hint = match self.anchor {
            Some(day) => format!(
                "Từ {}, chọn ngày kết thúc (tối đa {} ngày).",
                fmt::day_short(day),
                self.max_days
            ),
            None => "Chọn ngày bắt đầu, rồi ngày kết thúc.".into(),
        };
        let theme = cx.theme();
        v_flex()
            .id("range-panel")
            .test_support()
            .gap_2()
            .p_2()
            .rounded(theme.radius)
            .border_1()
            .border_color(theme.border)
            .child(h_flex().flex_wrap().gap_1().children(quick))
            .child(self.month(cx))
            .child(note("range-hint", hint, Tone::Muted, cx))
            .into_any_element()
    }
}

impl Render for DateRange {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let label = text(self.from, self.to);
        let days = (self.to - self.from).num_days() + 1;
        let muted = cx.theme().muted_foreground;
        let trigger = Button::new("chat-range")
            .small()
            .accessibility_label(label.clone())
            .aria_expanded(self.open)
            .child(
                h_flex()
                    .gap_2()
                    .child(label)
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(format!("{days} ngày")),
                    )
                    .child(Icon::new(IconName::ChevronDown).xsmall()),
            )
            .on_click(cx.listener(|this, _, _, cx| this.toggle(cx)));
        v_flex()
            .gap_1()
            .child(h_flex().child(trigger))
            .when(self.open, |range| {
                range.child(enter("panel", div().child(self.panel(cx))))
            })
    }
}

#[cfg(test)]
mod tests {
    // Not `*`: gpui has a `test` of its own.
    use super::{NaiveDate, quick_ranges, text};

    fn d(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).unwrap()
    }

    #[test]
    fn quick_ranges_across_a_year() {
        // A Friday.
        let ranges = quick_ranges(d(2027, 1, 1));
        assert_eq!(ranges[0].1, d(2026, 12, 26));
        assert_eq!(ranges[1].1, d(2026, 12, 28));
        assert_eq!(
            (ranges[2].1, ranges[2].2),
            (d(2026, 12, 21), d(2026, 12, 27))
        );
        assert_eq!(
            (ranges[4].1, ranges[4].2),
            (d(2026, 12, 1), d(2026, 12, 31))
        );
        assert_eq!(
            text(d(2026, 12, 26), d(2027, 1, 1)),
            "26/12/2026 – 01/01/2027"
        );
        assert_eq!(text(d(2026, 10, 23), d(2026, 10, 29)), "23/10 – 29/10/2026");
        assert_eq!(text(d(2026, 10, 23), d(2026, 10, 23)), "23/10/2026");
    }
}
