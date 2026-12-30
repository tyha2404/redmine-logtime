//! "Ngày nghỉ": how many days of each kind were taken this year, and which.

use chrono::Datelike as _;
use gpui_kit::base::{Disableable as _, TestSupportExt as _};
use gpui_kit::component::button::Button;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use logtime_core::leave::{Balance, LeaveDay, LeaveYear, leave_year};
use logtime_service::draft::hours_text;

use crate::leave_form::missing_settings;
use crate::model::calendar::today;
use crate::model::leave::Leave;
use crate::motion::grow;
use crate::theme::Status;
use crate::widgets::{Tone, card, icon_button, note, page_title, section, skeleton};
use crate::{fmt, model};

pub struct LeavePage {
    book: Entity<Leave>,
    year: i32,
    _sub: Subscription,
}

impl LeavePage {
    pub fn new(book: Entity<Leave>, cx: &mut Context<Self>) -> Self {
        let sub = cx.observe(&book, |_, _, cx| cx.notify());
        Self {
            book,
            year: today().year(),
            _sub: sub,
        }
    }

    /// Reads the year on screen again, keeping it there meanwhile.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let year = self.year;
        self.book.update(cx, |book, cx| book.reload(year, cx));
        cx.notify();
    }

    fn go(&mut self, year: i32, cx: &mut Context<Self>) {
        self.year = year;
        self.book.update(cx, |book, cx| book.need(year, cx));
        cx.notify();
    }

    fn header(&self, cx: &mut Context<Self>) -> AnyElement {
        let (year, now) = (self.year, today().year());
        let loading = self.book.read(cx).year(year).is_some_and(|y| y.loading);
        let step = |id, icon, label, to: i32| {
            icon_button(id, icon, label)
                .on_click(cx.listener(move |this, _, _, cx| this.go(to, cx)))
        };
        let previous = step(
            "leave-previous",
            "codicons/chevron-left.svg",
            "Năm trước",
            year - 1,
        );
        let next = step(
            "leave-next",
            "codicons/chevron-right.svg",
            "Năm sau",
            year + 1,
        );
        let shown = div()
            .id("leave-year")
            .test_support()
            .aria_label(year.to_string())
            .font_weight(FontWeight::SEMIBOLD)
            .child(year.to_string());
        let this_year = Button::new("leave-this-year")
            .small()
            .label("Năm nay")
            .disabled(year == now)
            .on_click(cx.listener(move |this, _, _, cx| this.go(now, cx)));
        let refresh = icon_button("leave-refresh", "codicons/refresh.svg", "Làm mới")
            .disabled(loading)
            .on_click(cx.listener(|this, _, _, cx| this.reload(cx)));
        h_flex()
            .flex_wrap()
            .gap_2()
            .child(div().flex_1().child(page_title("Ngày nghỉ")))
            .child(previous)
            .child(shown)
            .child(next.disabled(year > now))
            .child(this_year)
            .child(refresh)
            .into_any_element()
    }

    fn body(&self, cx: &mut Context<Self>) -> AnyElement {
        let year = self.book.read(cx).year(self.year);
        if let Some(error) = year.and_then(|y| y.error.clone()) {
            let again = Button::new("leave-retry")
                .small()
                .label("Thử lại")
                .on_click(cx.listener(|this, _, _, cx| this.reload(cx)));
            return v_flex()
                .gap_2()
                .child(note("leave-error", error, Tone::Bad, cx))
                .child(h_flex().child(again))
                .into_any_element();
        }
        let Some(entries) = year.and_then(|y| y.entries.as_ref()) else {
            return skeleton("leave-loading", 5, cx).into_any_element();
        };
        let settings = model::service(cx).settings();
        let year = leave_year(&settings, self.year, entries);
        let balances = year.balances.iter().map(|b| balance_card(b, cx));
        v_flex()
            .gap_3()
            .child(
                h_flex()
                    .flex_wrap()
                    .items_stretch()
                    .gap_2()
                    .children(balances),
            )
            .child(section("Từng ngày nghỉ"))
            .child(days(&year, settings.hours_per_day, cx))
            .into_any_element()
    }
}

/// "3.5 / 12 ngày", a tank for each day, and what is left.
fn balance_card(balance: &Balance, cx: &App) -> AnyElement {
    let used = fmt::days(balance.used);
    let all = balance.allowance.map(fmt::days);
    let (left, tone) = match balance.left() {
        None => ("không giới hạn".to_string(), Tone::Muted),
        Some(left) if left < 0.0 => (format!("vượt {} ngày", fmt::days(-left)), Tone::Warn),
        Some(0.0) => ("đã dùng hết".into(), Tone::Muted),
        Some(left) => (format!("còn {} ngày", fmt::days(left)), Tone::Muted),
    };
    let of = all
        .as_ref()
        .map(|all| format!(" trên {all}"))
        .unwrap_or_default();
    let label = &balance.kind.label;
    let said = format!("{label}: đã nghỉ {used}{of} ngày, {left}");
    let count = match &all {
        Some(all) => format!("{used} / {all} ngày"),
        None => format!("{used} ngày"),
    };
    let theme = cx.theme();
    let slots = balance.allowance.unwrap_or(0.0).max(balance.used).ceil() as usize;
    let tanks = (0..slots).map(|n| {
        let full = (balance.used - n as f64).clamp(0.0, 1.0) as f32;
        let beyond = balance.allowance.is_some_and(|all| n as f64 >= all);
        let color = if beyond {
            theme.warning
        } else {
            Status::Leave.color(cx)
        };
        let level = grow(("tank", n), full, move |full| {
            div()
                .w_full()
                .h(relative(full))
                .bg(color)
                .into_any_element()
        });
        div()
            .flex()
            .items_end()
            .w(px(10.))
            .h(px(18.))
            .overflow_hidden()
            .rounded(px(2.))
            .bg(theme.secondary)
            .child(level)
    });
    let body = card(cx)
        .min_w(px(200.))
        .flex_1()
        .child(div().text_sm().child(label.clone()))
        .child(div().text_lg().font_weight(FontWeight::BOLD).child(count))
        .child(h_flex().flex_wrap().gap_1().children(tanks))
        .child(
            div()
                .text_sm()
                .text_color(tone.color(cx))
                .child(sentence(&left)),
        );
    div()
        .id(SharedString::from(format!("balance-{}", balance.kind.key)))
        .test_support()
        .aria_label(said)
        .flex()
        .flex_1()
        .child(body)
        .into_any_element()
}

/// "còn 2 ngày" → "Còn 2 ngày."
fn sentence(text: &str) -> String {
    let mut letters = text.chars();
    let first = letters.next().map(|c| c.to_uppercase().to_string());
    format!("{}{}.", first.unwrap_or_default(), letters.as_str())
}

/// The days off by month, newest first.
fn days(year: &LeaveYear, quota: f64, cx: &App) -> AnyElement {
    if year.days.is_empty() {
        let text = "Năm này chưa có ngày nghỉ. Muốn xin nghỉ, chọn ngày trên Lịch tháng.";
        return note("leave-days-empty", text, Tone::Muted, cx).into_any_element();
    }
    let mut months: Vec<(u32, Vec<&LeaveDay>)> = Vec::new();
    for day in year.days.iter().rev() {
        let month = day.date.month();
        match months.last_mut().filter(|(m, _)| *m == month) {
            Some((_, days)) => days.push(day),
            None => months.push((month, vec![day])),
        }
    }
    let months = months.into_iter().map(|(month, days)| {
        card(cx)
            .child(section(format!("Tháng {month}")))
            .children(days.into_iter().map(|day| line(day, quota, cx)))
    });
    v_flex().gap_2().children(months).into_any_element()
}

fn line(day: &LeaveDay, quota: f64, cx: &App) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    let span = if day.days >= 1.0 {
        "Cả ngày"
    } else {
        "Nửa ngày"
    };
    // Said only when the hours are not a whole or half day.
    let odd = (day.hours - day.days * quota).abs() > 1e-6;
    let span = match odd {
        true => format!("{span} ({})", hours_text(day.hours)),
        false => span.to_string(),
    };
    let date = fmt::day_long(day.date);
    let issue = day.issue_id.map(|id| format!("#{id}")).unwrap_or_default();
    let label = &day.kind.label;
    let id = format!("leave-day-{}-{}", day.date, day.kind.key);
    h_flex()
        .id(SharedString::from(id))
        .test_support()
        .aria_label(format!("{date}, {label}, {span}, {issue}"))
        .gap_2()
        .text_sm()
        .child(div().w(px(130.)).flex_shrink_0().child(date))
        .child(div().flex_1().min_w_0().truncate().child(label.clone()))
        .child(div().flex_shrink_0().child(span))
        .when(!issue.is_empty(), |line| {
            line.child(div().flex_shrink_0().text_color(muted).child(issue))
        })
        .into_any_element()
}

impl Render for LeavePage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let none = model::service(cx).settings().leave_types.is_empty();
        let (header, body) = if none {
            let text = "Chưa cài loại nghỉ. Vào Cài đặt, mục Nghỉ phép, bấm “Tìm trên Redmine”.";
            let missing = missing_settings("leave-none", text, cx);
            (page_title("Ngày nghỉ").into_any_element(), missing)
        } else {
            (self.header(cx), self.body(cx))
        };
        let body = v_flex().size_full().overflow_y_scrollbar().child(body);
        v_flex()
            .id("page-leave")
            .test_support()
            .size_full()
            .p_3()
            .gap_3()
            .child(header)
            .child(div().flex_1().min_h_0().child(body))
    }
}
