//! End-of-day reminder: when it is due, what is still missing and the words for it.

use chrono::{Datelike, NaiveDate, NaiveDateTime, NaiveTime};

use crate::Settings;

const EPS: f64 = 1e-6;

/// "17:30" → 17:30; anything else → None (reminder off).
pub fn parse_time(s: &str) -> Option<NaiveTime> {
    NaiveTime::parse_from_str(s.trim(), "%H:%M").ok()
}

/// Whether to check now: reminders on, a workday, past the time, and not
/// yet done today.
pub fn due(settings: &Settings, now: NaiveDateTime, last: Option<NaiveDate>) -> bool {
    let Some(at) = parse_time(&settings.reminder_time) else {
        return false;
    };
    let today = now.date();
    settings.reminder_enabled
        && settings.is_workday(today)
        && now.time() >= at
        && last != Some(today)
}

/// Monday of `date`'s week.
pub fn week_start(date: NaiveDate) -> NaiveDate {
    date - chrono::Duration::days(date.weekday().num_days_from_monday() as i64)
}

/// Hours still missing, from (date, hours) pairs logged on Redmine (leave
/// included): today's, and the week's workdays up to today.
pub fn shortfall(settings: &Settings, today: NaiveDate, logged: &[(NaiveDate, f64)]) -> (f64, f64) {
    let hpd = settings.hours_per_day;
    let on = |d: NaiveDate| {
        logged
            .iter()
            .filter(|(x, _)| *x == d)
            .map(|(_, h)| h)
            .sum::<f64>()
    };
    let today_missing = if settings.is_workday(today) {
        (hpd - on(today)).max(0.0)
    } else {
        0.0
    };
    let week_missing = week_start(today)
        .iter_days()
        .take_while(|d| *d <= today)
        .filter(|d| settings.is_workday(*d))
        .map(|d| (hpd - on(d)).max(0.0))
        .sum();
    (today_missing, week_missing)
}

pub fn fmt_h(h: f64) -> String {
    // `+ 0.0` turns -0.0 (the sum of no hours) into 0.0, which prints "0".
    let s = format!("{:.2}", h + 0.0);
    s.trim_end_matches('0').trim_end_matches('.').to_string() + "h"
}

/// Title and body of the notification, or None when nothing is missing.
/// `always` gives an answer even then (the tray's "check now").
pub fn message(
    settings: &Settings,
    today_missing: f64,
    week_missing: f64,
    always: bool,
) -> Option<(String, String)> {
    let hpd = settings.hours_per_day;
    if today_missing < EPS && week_missing < EPS {
        return always.then(|| {
            (
                "Đã log đủ giờ".into(),
                format!("Hôm nay và cả tuần đều đủ {}.", fmt_h(hpd)),
            )
        });
    }
    let mut body = if today_missing > EPS {
        format!(
            "Hôm nay mới log {} trên {}.",
            fmt_h(hpd - today_missing),
            fmt_h(hpd)
        )
    } else {
        "Hôm nay đã đủ giờ.".to_string()
    };
    if week_missing > today_missing + EPS {
        body += &format!(" Tuần này còn thiếu {}.", fmt_h(week_missing));
    }
    body += " Mở app để ghi.";
    Some(("Chưa log đủ giờ".into(), body))
}

/// The menu's status line from this week's (date, hours) on Redmine, leave included.
pub fn status(settings: &Settings, today: NaiveDate, logged: &[(NaiveDate, f64)]) -> String {
    let hpd = settings.hours_per_day;
    let (today_missing, week_missing) = shortfall(settings, today, logged);
    let today_hours: f64 = logged
        .iter()
        .filter(|(d, _)| *d == today)
        .map(|(_, h)| h)
        .sum();
    let mut line = if settings.is_workday(today) {
        format!("Hôm nay {} / {}", fmt_h(today_hours), fmt_h(hpd))
    } else if today_hours > 0.0 {
        format!("Hôm nay nghỉ, đã log {}", fmt_h(today_hours))
    } else {
        "Hôm nay nghỉ".into()
    };
    // Earlier days of the week still short, beyond today.
    if week_missing > today_missing + 1e-6 {
        line += &format!(" · tuần còn thiếu {}", fmt_h(week_missing));
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 10, day).unwrap()
    }

    fn at(day: u32, h: u32, m: u32) -> NaiveDateTime {
        d(day).and_hms_opt(h, m, 0).unwrap()
    }

    #[test]
    fn due_on_workdays_after_the_time_once_a_day() {
        let s = Settings::default(); // 17:30, Monday–Friday
        assert!(!due(&s, at(29, 17, 29), None));
        assert!(due(&s, at(29, 17, 30), None));
        assert!(!due(&s, at(29, 18, 0), Some(d(29))));
        assert!(due(&s, at(30, 9, 0).with_hour_min(17, 45), Some(d(29))));
        // Saturday 31/10 and a holiday are skipped.
        assert!(!due(&s, at(31, 18, 0), None));
        let holiday = Settings {
            holidays: vec![d(29)],
            ..Settings::default()
        };
        assert!(!due(&holiday, at(29, 18, 0), None));
        let off = Settings {
            reminder_enabled: false,
            ..Settings::default()
        };
        assert!(!due(&off, at(29, 18, 0), None));
        let bad = Settings {
            reminder_time: "5pm".into(),
            ..Settings::default()
        };
        assert!(!due(&bad, at(29, 18, 0), None));
    }

    #[test]
    fn shortfall_counts_today_and_the_week_so_far() {
        let s = Settings::default();
        // Week of Mon 26/10: Mon 8h, Tue 4h + 4h leave, Wed 5h, Thu 3h (today).
        let logged = [
            (d(26), 8.0),
            (d(27), 4.0),
            (d(27), 4.0),
            (d(28), 5.0),
            (d(29), 3.0),
        ];
        assert_eq!(shortfall(&s, d(29), &logged), (5.0, 8.0));
        assert_eq!(week_start(d(29)), d(26));
        // Saturday: nothing is due today; the week still counts Mon–Fri.
        assert_eq!(shortfall(&s, d(31), &logged).0, 0.0);
    }

    #[test]
    fn hours_print_without_a_minus_zero() {
        let none: f64 = std::iter::empty::<f64>().sum();
        assert_eq!(fmt_h(none), "0h");
        assert_eq!(fmt_h(2.5), "2.5h");
        assert_eq!(fmt_h(8.0), "8h");
    }

    #[test]
    fn message_says_what_is_missing() {
        let s = Settings::default();
        let (title, body) = message(&s, 5.0, 8.0, false).unwrap();
        assert_eq!(title, "Chưa log đủ giờ");
        assert_eq!(
            body,
            "Hôm nay mới log 3h trên 8h. Tuần này còn thiếu 8h. Mở app để ghi."
        );
        let (_, body) = message(&s, 0.0, 2.5, false).unwrap();
        assert!(body.starts_with("Hôm nay đã đủ giờ. Tuần này còn thiếu 2.5h."));
        assert!(message(&s, 0.0, 0.0, false).is_none());
        assert_eq!(message(&s, 0.0, 0.0, true).unwrap().0, "Đã log đủ giờ");
    }

    #[test]
    fn status_shows_today_and_what_the_week_still_misses() {
        let s = Settings::default();
        // Thursday 29/10: Mon 8h, Tue 8h, Wed 5h, today 2h + 1.5h.
        let logged = [
            (d(26), 8.0),
            (d(27), 8.0),
            (d(28), 5.0),
            (d(29), 2.0),
            (d(29), 1.5),
        ];
        assert_eq!(
            status(&s, d(29), &logged),
            "Hôm nay 3.5h / 8h · tuần còn thiếu 7.5h"
        );
        // Nothing logged yet today.
        assert_eq!(
            status(&s, d(29), &logged[..3]),
            "Hôm nay 0h / 8h · tuần còn thiếu 11h"
        );
        // Only today short: the week adds nothing.
        let logged = [(d(26), 8.0), (d(27), 8.0), (d(28), 8.0), (d(29), 6.0)];
        assert_eq!(status(&s, d(29), &logged), "Hôm nay 6h / 8h");
    }

    #[test]
    fn days_off_mention_hours_only_when_logged() {
        let s = Settings::default();
        // Saturday 31/10, the week before it full.
        let mut logged: Vec<_> = (26..=30).map(|day| (d(day), 8.0)).collect();
        assert_eq!(status(&s, d(31), &logged), "Hôm nay nghỉ");
        logged.push((d(31), 2.0));
        assert_eq!(status(&s, d(31), &logged), "Hôm nay nghỉ, đã log 2h");
    }

    trait WithHourMin {
        fn with_hour_min(self, h: u32, m: u32) -> NaiveDateTime;
    }
    impl WithHourMin for NaiveDateTime {
        fn with_hour_min(self, h: u32, m: u32) -> NaiveDateTime {
            self.date().and_hms_opt(h, m, 0).unwrap()
        }
    }
}
