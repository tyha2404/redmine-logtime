//! What each reported day adds up to, and what deserves a second look.

use chrono::NaiveDate;
use logtime_core::Settings;

use super::{Draft, EPS};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DayState {
    Short,
    Full,
    Over,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DayView {
    pub date: NaiveDate,
    pub workday: bool,
    pub existing: f64,
    pub planned: f64,
    pub state: DayState,
    pub warnings: Vec<String>,
}

/// Hours as typed ("1,5"), to the nearest quarter; None for anything else.
pub fn parse_hours(typed: &str) -> Option<f64> {
    let hours: f64 = typed.trim().replace(',', ".").parse().ok()?;
    (hours.is_finite() && hours >= 0.0).then(|| (hours * 4.0).round() / 4.0)
}

/// "7.5h", "8h".
pub fn hours_text(hours: f64) -> String {
    let s = format!("{:.2}", hours + 0.0);
    format!("{}h", s.trim_end_matches('0').trim_end_matches('.'))
}

/// Unknown lines quoted before "và N dòng khác".
const SHOWN: usize = 5;

impl Draft {
    /// The reported days worth showing.
    pub fn days(&self, settings: &Settings) -> Vec<DayView> {
        let Some(view) = &self.view else {
            return Vec::new();
        };
        let leave = self.leave_rows();
        let has_work = |date| {
            let mut days = view.analysis.tasks.iter().flat_map(|t| &t.days);
            days.any(|d| d.date == date)
        };
        view.days
            .iter()
            .filter(|d| {
                d.workday
                    || d.existing_hours > 0.0
                    || leave.iter().any(|l| l.row.date == d.date)
                    || has_work(d.date)
            })
            .map(|d| self.day(d.date, settings))
            .collect()
    }

    /// One day's total against the daily hours.
    pub fn day(&self, date: NaiveDate, settings: &Settings) -> DayView {
        let mut days = self.view.iter().flat_map(|v| &v.days);
        let day = days.find(|d| d.date == date);
        let (workday, existing) = day.map_or((false, 0.0), |d| (d.workday, d.existing_hours));
        let planned: f64 = self
            .every_row()
            .into_iter()
            .filter(|r| r.date == date && (r.on || r.written))
            .map(|r| r.hours)
            .sum();
        let total = existing + planned;
        let quota = settings.hours_per_day;
        let state = if total > quota + EPS {
            DayState::Over
        } else if total + EPS >= quota {
            DayState::Full
        } else {
            DayState::Short
        };
        let mut warnings = Vec::new();
        let full = hours_text(quota);
        if !workday && planned > EPS {
            warnings.push("Ngày nghỉ hoặc ngày lễ.".into());
        }
        if self.view.iter().any(|v| v.missing.contains(&date)) {
            warnings.push("Không có báo cáo, có thể là ngày nghỉ.".into());
        }
        if state == DayState::Over {
            warnings.push(format!("Vượt {} so với {full}.", hours_text(total - quota)));
        } else if workday && state == DayState::Short {
            let short = hours_text(quota - total);
            warnings.push(format!("Còn thiếu {short} để đủ {full}."));
        }
        warnings.extend(self.left_out(date));
        DayView {
            date,
            workday,
            existing,
            planned,
            state,
            warnings,
        }
    }

    /// What a quick match left out of `date`.
    fn left_out(&self, date: NaiveDate) -> Vec<String> {
        let Some(view) = &self.view else {
            return Vec::new();
        };
        let analysis = &view.analysis;
        let mut notes = Vec::new();
        let lines: Vec<String> = analysis
            .unmatched
            .iter()
            .filter(|u| u.date == date)
            .map(|u| format!("“{}”", u.text))
            .collect();
        if !lines.is_empty() {
            let count = lines.len();
            let shown = lines[..count.min(SHOWN)].join(", ");
            let more = match count.checked_sub(SHOWN) {
                Some(n) if n > 0 => format!(" và {n} dòng khác"),
                _ => String::new(),
            };
            notes.push(format!("Còn {count} việc chưa nhận ra: {shown}{more}."));
        }
        if analysis.unwritten_leave.iter().any(|l| l.date == date) {
            notes.push("Báo cáo có nghỉ phép, chưa ghi. Dùng Xin nghỉ trên Lịch tháng.".into());
        }
        notes
    }
}
