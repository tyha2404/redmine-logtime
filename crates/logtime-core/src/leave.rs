//! Leave as HR runs it: one project per kind of leave, a parent issue per
//! month in each ("Xin nghỉ phép Tháng 10.2026"), and one sub-task per day
//! off ("BE - Tên xin nghỉ phép ngày 29/10/2026").

use std::collections::BTreeMap;

use chrono::{Datelike as _, NaiveDate, Weekday};
use redmine_client::TimeEntry;

use crate::settings::{LeaveType, Settings, default_allowance};

/// Hours closer than this are the same.
const EPS: f64 = 1e-6;

fn hours_text(hours: f64) -> String {
    let text = format!("{hours:.2}");
    format!("{}h", text.trim_end_matches('0').trim_end_matches('.'))
}

/// Which part of a day is off. `Half` is a half day without saying which.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Span {
    Full,
    Morning,
    Afternoon,
    Half,
}

impl Span {
    pub fn hours(self, hours_per_day: f64) -> f64 {
        match self {
            Span::Full => hours_per_day,
            _ => hours_per_day / 2.0,
        }
    }

    /// The span that `hours` of leave on one day amount to.
    pub fn of_hours(hours: f64, hours_per_day: f64) -> Self {
        if hours + 1e-6 >= hours_per_day {
            Span::Full
        } else {
            Span::Half
        }
    }
}

/// "BE - Tên xin nghỉ phép ngày 29/10/2026", the way colleagues name theirs.
pub fn subject(name: &str, verb: &str, date: NaiveDate, span: Span) -> String {
    let when = match span {
        Span::Full => "ngày",
        Span::Morning => "sáng ngày",
        Span::Afternoon => "chiều ngày",
        Span::Half => "1/2 ngày",
    };
    let date = date.format("%d/%m/%Y").to_string();
    [name.trim(), verb, when, &date]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The comment of the time entry on a leave issue.
pub fn comment(label: &str, span: Span) -> String {
    match span {
        Span::Full => label.to_string(),
        _ => format!("{label} nửa ngày"),
    }
}

/// What a project holds, from its name: (key, label, verb for the subject).
/// `None` when the name does not look like a leave project.
pub fn classify_project(name: &str) -> Option<(&'static str, &'static str, &'static str)> {
    let n = name.to_lowercase();
    if !(n.contains("leave") || n.contains("nghỉ")) {
        return None;
    }
    Some(if n.contains("unpaid") || n.contains("không lương") {
        ("unpaid", "Nghỉ không lương", "xin nghỉ không lương")
    } else if n.contains("sick") || n.contains("đột xuất") || n.contains("ốm") {
        ("sick", "Nghỉ đột xuất", "xin nghỉ đột xuất")
    } else if n.contains("annual") || n.contains("phép năm") || n.contains("nghỉ phép") {
        ("annual", "Nghỉ phép năm", "xin nghỉ phép")
    } else {
        ("other", "Nghỉ khác", "xin nghỉ")
    })
}

/// True when `subject` names the month, as "10.2026", "T10.2026",
/// "Tháng 10/2026" or "10-2026" (leading zero optional).
pub fn mentions_month(subject: &str, year: i32, month: u32) -> bool {
    let chars: Vec<char> = subject.chars().collect();
    let year = year.to_string();
    for (i, _) in chars.iter().enumerate() {
        // A month number starts here only if no digit precedes it.
        if i > 0 && chars[i - 1].is_ascii_digit() {
            continue;
        }
        let digits: String = chars[i..]
            .iter()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        if digits.is_empty() || digits.len() > 2 || digits.parse::<u32>().ok() != Some(month) {
            continue;
        }
        let rest: String = chars[i + digits.len()..].iter().collect();
        let mut rest = rest.chars();
        if !matches!(rest.next(), Some('.' | '/' | '-')) {
            continue;
        }
        let tail: String = rest.collect();
        if tail.starts_with(&year) && !tail[year.len()..].starts_with(|c: char| c.is_ascii_digit())
        {
            return true;
        }
    }
    false
}

/// The part of a leave issue's subject before the leave itself, which is how
/// the person names themselves: "BE - Tên off đột xuất ngày 19/10" → "BE - Tên".
pub fn name_from_subject(subject: &str) -> Option<String> {
    let chars: Vec<char> = subject.chars().collect();
    // Lowercase char by char so positions stay aligned with `chars`.
    let lower: Vec<char> = chars
        .iter()
        .map(|c| c.to_lowercase().next().unwrap_or(*c))
        .collect();
    let lower: String = lower.into_iter().collect();
    let cut = [" xin ", " off ", " nghỉ ", "-nghỉ ", "- nghỉ "]
        .iter()
        .filter_map(|m| lower.find(m).map(|b| lower[..b].chars().count()))
        .min()?;
    let name: String = chars[..cut].iter().collect();
    let name = name.trim().trim_end_matches(['-', ':']).trim();
    (!name.is_empty()).then(|| name.to_string())
}

/// Why `date` cannot take `span` of leave, or None when it can: days off need none, and a day holds
/// one workday of leave at most, counting what `entries` of the year already hold.
pub fn why_not(
    settings: &Settings,
    date: NaiveDate,
    span: Span,
    entries: &[TimeEntry],
) -> Option<String> {
    let day = date.format("%d/%m");
    if settings.holidays.contains(&date) {
        return Some(format!("{day} là ngày lễ, không cần xin nghỉ."));
    }
    if !settings.is_workday(date) {
        let name = match date.weekday() {
            Weekday::Sat => "Thứ bảy".to_string(),
            Weekday::Sun => "Chủ nhật".to_string(),
            _ => format!("Ngày {day}"),
        };
        return Some(format!(
            "{name} không phải ngày làm việc, không cần xin nghỉ."
        ));
    }
    let on_day = |e: &&TimeEntry| e.spent_on == date && settings.is_leave_project(e.project.id);
    let logged: Vec<_> = entries.iter().filter(on_day).collect();
    let taken: f64 = logged.iter().map(|e| e.hours).sum();
    let quota = settings.hours_per_day;
    if taken + span.hours(quota) <= quota + EPS {
        return None;
    }
    let place = |e: &&TimeEntry| match &e.issue {
        Some(issue) => format!("#{}", issue.id),
        None => e.project.name.clone(),
    };
    let places = logged.iter().map(place).collect::<Vec<_>>().join(", ");
    if taken + EPS >= quota {
        return Some(format!("Ngày này đã nghỉ cả ngày ({places})."));
    }
    let (taken, free) = (hours_text(taken), hours_text(quota - taken));
    Some(format!(
        "Ngày này đã nghỉ {taken} ({places}); chỉ xin thêm được {free}. Chọn buổi sáng hoặc buổi chiều."
    ))
}

/// A leave's hours on one date as days, to the nearest half: HR counts whole and half days, and a
/// 7h entry on an 8h day is still a day off.
pub fn days_of(hours: f64, hours_per_day: f64) -> f64 {
    ((hours / hours_per_day * 2.0).round() / 2.0).max(0.5)
}

/// One date off, of one kind.
#[derive(Debug, Clone, PartialEq)]
pub struct LeaveDay {
    pub date: NaiveDate,
    pub kind: LeaveType,
    pub hours: f64,
    pub days: f64,
    pub issue_id: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Balance {
    pub kind: LeaveType,
    /// Days a year; None without a limit.
    pub allowance: Option<f64>,
    pub used: f64,
}

impl Balance {
    /// Below zero once more was taken than allowed; None without a limit.
    pub fn left(&self) -> Option<f64> {
        self.allowance.map(|all| all - self.used)
    }
}

/// The leave of one year, by date and by kind.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LeaveYear {
    /// Oldest first.
    pub days: Vec<LeaveDay>,
    pub balances: Vec<Balance>,
}

pub fn leave_year(settings: &Settings, year: i32, entries: &[TimeEntry]) -> LeaveYear {
    let mut by_day: BTreeMap<(NaiveDate, u32), LeaveDay> = BTreeMap::new();
    for entry in entries.iter().filter(|e| e.spent_on.year() == year) {
        let mut kinds = settings.leave_types.iter();
        let Some(kind) = kinds.find(|k| k.project_id == entry.project.id) else {
            continue;
        };
        let day = by_day
            .entry((entry.spent_on, kind.project_id))
            .or_insert_with(|| LeaveDay {
                date: entry.spent_on,
                kind: kind.clone(),
                hours: 0.0,
                days: 0.0,
                issue_id: None,
            });
        day.hours += entry.hours;
        day.days = days_of(day.hours, settings.hours_per_day);
        day.issue_id = day.issue_id.or(entry.issue.as_ref().map(|i| i.id));
    }
    let days: Vec<_> = by_day.into_values().collect();
    let balance = |kind: &LeaveType| {
        let mine = days.iter().filter(|d| d.kind.project_id == kind.project_id);
        Balance {
            allowance: kind.days_per_year.or_else(|| default_allowance(&kind.key)),
            used: mine.map(|d| d.days).sum(),
            kind: kind.clone(),
        }
    };
    let balances = settings.leave_types.iter().map(balance).collect();
    LeaveYear { days, balances }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_a_day_off_like_colleagues_do() {
        let day = NaiveDate::from_ymd_opt(2026, 10, 29).unwrap();
        assert_eq!(
            subject(" BE - Tên ", "xin nghỉ phép", day, Span::Full),
            "BE - Tên xin nghỉ phép ngày 29/10/2026"
        );
        assert_eq!(
            subject("", "xin nghỉ", day, Span::Morning),
            "xin nghỉ sáng ngày 29/10/2026"
        );
        assert_eq!(
            subject("A", "off", day, Span::Afternoon),
            "A off chiều ngày 29/10/2026"
        );
        assert_eq!(
            subject("A", "off", day, Span::Half),
            "A off 1/2 ngày 29/10/2026"
        );
        assert_eq!((Span::Full.hours(8.0), Span::Half.hours(8.0)), (8.0, 4.0));
        assert_eq!(Span::of_hours(8.0, 8.0), Span::Full);
        assert_eq!(Span::of_hours(4.0, 8.0), Span::Half);
        assert_eq!(comment("Nghỉ phép năm", Span::Full), "Nghỉ phép năm");
        assert_eq!(
            comment("Nghỉ phép năm", Span::Half),
            "Nghỉ phép năm nửa ngày"
        );
    }

    #[test]
    fn finds_the_month_in_hr_subjects() {
        assert!(mentions_month("Xin nghỉ phép Tháng 10.2026", 2026, 10));
        assert!(mentions_month(
            "Xin nghỉ phép Đột Xuất Tháng 09.2026",
            2026,
            9
        ));
        assert!(mentions_month(
            "Xin nghỉ phép Không Lương T04.2026",
            2026,
            4
        ));
        assert!(mentions_month("Xin Nghỉ Phép Năm Tháng 05.2026", 2026, 5));
        assert!(mentions_month("Nghỉ phép 5/2026", 2026, 5));
        assert!(!mentions_month("Xin nghỉ phép Tháng 11.2026", 2026, 1));
        assert!(!mentions_month("Xin nghỉ phép Tháng 10.2025", 2026, 10));
        assert!(!mentions_month("Xin nghỉ phép Tháng 10.20261", 2026, 10));
        assert!(!mentions_month("Townhall Q3 công ty", 2026, 10));
    }

    #[test]
    fn learns_the_name_prefix() {
        let n = |s| name_from_subject(s);
        assert_eq!(
            n("BE - Tên off đột xuất ngày 19/10").as_deref(),
            Some("BE - Tên")
        );
        assert_eq!(
            n("CS - Tên Đệm xin nghỉ phép ngày 01 - 02/10").as_deref(),
            Some("CS - Tên Đệm")
        );
        assert_eq!(
            n("DevOps: Họ Đệm Tên xin nghỉ phép không lương").as_deref(),
            Some("DevOps: Họ Đệm Tên")
        );
        assert_eq!(
            n("PS-Đệm Tên-Nghỉ phép ngày 29/10/2026").as_deref(),
            Some("PS-Đệm Tên")
        );
        assert_eq!(
            n("TL - Đệm Tên nghỉ phép 05-06/10").as_deref(),
            Some("TL - Đệm Tên")
        );
        assert_eq!(n("Townhall Q3 công ty"), None);
    }

    #[test]
    fn classifies_leave_projects() {
        assert_eq!(classify_project("Annual Leave").unwrap().0, "annual");
        assert_eq!(classify_project("Sick Leave").unwrap().0, "sick");
        assert_eq!(classify_project("Unpaid Leave").unwrap().0, "unpaid");
        assert!(classify_project("Public Holiday").is_none());
        assert!(classify_project("Internal Meeting").is_none());
    }

    fn d(month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, month, day).unwrap()
    }

    fn settings() -> Settings {
        let kind = |key: &str, project_id: u32, days: Option<f64>| {
            serde_json::json!({"key": key, "label": key, "project_id": project_id, "project_name": key,
                "activity_id": null, "verb": "xin nghỉ", "days_per_year": days})
        };
        serde_json::from_value(serde_json::json!({
            "holidays": ["2026-10-28"],
            "leave_types": [kind("annual", 108, None), kind("sick", 109, Some(2.0)), kind("unpaid", 110, None)],
        }))
        .unwrap()
    }

    fn entry(date: NaiveDate, project: u32, hours: f64) -> TimeEntry {
        serde_json::from_value(serde_json::json!({
            "id": 1, "project": {"id": project, "name": "Nghỉ"}, "issue": {"id": 700}, "user": {"id": 5, "name": "A"},
            "activity": {"id": 9, "name": "Leave"}, "hours": hours, "comments": "", "spent_on": date,
        }))
        .unwrap()
    }

    #[test]
    fn why_a_day_takes_no_leave() {
        let settings = settings();
        let why = |date, span, entries: &[TimeEntry]| why_not(&settings, date, span, entries);
        // 29/10/2026 is a Thursday.
        let day = d(10, 29);
        assert_eq!(why(day, Span::Full, &[]), None);
        assert_eq!(
            why(d(10, 28), Span::Full, &[]).unwrap(),
            "28/10 là ngày lễ, không cần xin nghỉ."
        );
        assert_eq!(
            why(d(10, 31), Span::Full, &[]).unwrap(),
            "Thứ bảy không phải ngày làm việc, không cần xin nghỉ."
        );
        assert!(
            why(d(11, 1), Span::Morning, &[])
                .unwrap()
                .starts_with("Chủ nhật")
        );
        let four_days = Settings {
            workdays: vec![1, 2, 3, 5],
            ..settings.clone()
        };
        let thursday = why_not(&four_days, day, Span::Full, &[]).unwrap();
        assert!(thursday.starts_with("Ngày 29/10 không phải"), "{thursday}");

        // Work that day, or leave on another day, takes no room.
        let other = [entry(day, 1, 8.0), entry(d(10, 30), 108, 8.0)];
        assert_eq!(why(day, Span::Full, &other), None);
        let whole = why(day, Span::Morning, &[entry(day, 108, 8.0)]).unwrap();
        assert_eq!(whole, "Ngày này đã nghỉ cả ngày (#700).");
        let half = [entry(day, 109, 4.0)];
        assert_eq!(
            why(day, Span::Afternoon, &half),
            None,
            "the other half is free"
        );
        let more = why(day, Span::Full, &half).unwrap();
        assert!(
            more.contains("đã nghỉ 4h (#700); chỉ xin thêm được 4h"),
            "{more}"
        );
    }

    #[test]
    fn balances_count_half_days() {
        assert_eq!(days_of(8.0, 8.0), 1.0);
        assert_eq!(days_of(7.0, 8.0), 1.0, "nearly a day is a day");
        assert_eq!(days_of(4.0, 8.0), 0.5);
        assert_eq!(days_of(1.0, 8.0), 0.5, "never nothing");
        let entries = [
            entry(d(10, 29), 109, 4.0),
            entry(d(3, 2), 108, 4.0),
            entry(d(3, 2), 108, 4.0),
            entry(d(5, 4), 109, 8.0),
            entry(d(5, 5), 109, 8.0),
            // Work, and leave of another year.
            entry(d(5, 6), 1, 8.0),
            entry(NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(), 108, 8.0),
        ];
        let year = leave_year(&settings(), 2026, &entries);
        let days: Vec<_> = year.days.iter().map(|l| (l.date, l.days)).collect();
        let expected = [
            (d(3, 2), 1.0),
            (d(5, 4), 1.0),
            (d(5, 5), 1.0),
            (d(10, 29), 0.5),
        ];
        assert_eq!(days, expected);
        assert_eq!(year.days[0].issue_id, Some(700));
        let left: Vec<_> = year.balances.iter().map(|b| (b.used, b.left())).collect();
        // 12 days of annual leave when Settings name no number; unpaid leave has no limit.
        assert_eq!(left, [(1.0, Some(11.0)), (2.5, Some(-0.5)), (0.0, None)]);
    }
}
