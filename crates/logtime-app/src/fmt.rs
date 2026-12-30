//! How hours, dates and names read, as in the old app.

use chrono::{Datelike as _, NaiveDate, Weekday};
use logtime_core::calendar::DayStatus;

use crate::theme::Status;

/// "8h", "7.5h", "0.25h".
pub fn hours(h: f64) -> String {
    let text = format!("{:.2}", h + 0.0);
    format!("{}h", text.trim_end_matches('0').trim_end_matches('.'))
}

/// "12", "11.5": days of leave.
pub fn days(n: f64) -> String {
    let text = format!("{:.1}", n + 0.0);
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// "Thứ tư, 28/10".
pub fn day_long(date: NaiveDate) -> String {
    let name = match date.weekday() {
        Weekday::Mon => "Thứ hai",
        Weekday::Tue => "Thứ ba",
        Weekday::Wed => "Thứ tư",
        Weekday::Thu => "Thứ năm",
        Weekday::Fri => "Thứ sáu",
        Weekday::Sat => "Thứ bảy",
        Weekday::Sun => "Chủ nhật",
    };
    format!("{name}, {}", day_short(date))
}

pub fn day_short(date: NaiveDate) -> String {
    date.format("%d/%m").to_string()
}

pub fn status_label(status: DayStatus) -> &'static str {
    match status {
        DayStatus::Full => "Đủ giờ",
        DayStatus::Partial => "Thiếu giờ",
        DayStatus::Missing => "Chưa log",
        DayStatus::Over => "Vượt giờ",
        DayStatus::Leave => "Nghỉ phép",
        DayStatus::Weekend => "Ngày nghỉ",
        DayStatus::Holiday => "Ngày lễ",
        DayStatus::Future => "Chưa tới",
    }
}

pub fn status_color(status: DayStatus) -> Status {
    match status {
        DayStatus::Full => Status::Full,
        DayStatus::Partial => Status::Partial,
        DayStatus::Missing => Status::Missing,
        DayStatus::Over => Status::Over,
        DayStatus::Leave => Status::Leave,
        DayStatus::Weekend | DayStatus::Holiday | DayStatus::Future => Status::Off,
    }
}

/// Vietnamese names end with the given name: "Họ Đệm Tên" gives "HT".
pub fn initials(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    let letters: String = match words.as_slice() {
        [] => "?".into(),
        [only] => only.chars().take(2).collect(),
        [first, .., last] => first.chars().take(1).chain(last.chars().take(1)).collect(),
    };
    letters.to_uppercase()
}

/// "30/12/2026 09:05" on this machine, from a UTC time of the database.
pub fn timestamp(utc: &str) -> String {
    match chrono::DateTime::parse_from_rfc3339(utc) {
        Ok(time) => {
            let here = time.with_timezone(&chrono::Local);
            here.format("%d/%m/%Y %H:%M").to_string()
        }
        Err(_) => utc.to_string(),
    }
}

/// "redmine.congty.vn" from the saved address.
pub fn host(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    rest.split('/').next().unwrap_or(rest).to_string()
}
