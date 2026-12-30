//! The workdays still short of hours, and which chat messages can report them.

use chrono::{Days, NaiveDate};

use crate::calendar::{DayStatus, MonthSummary};

/// Workdays of the month, up to `today`, with less than the daily hours.
pub fn short_days(summary: &MonthSummary, today: NaiveDate) -> Vec<NaiveDate> {
    summary
        .days
        .iter()
        .filter(|d| matches!(d.status, DayStatus::Missing | DayStatus::Partial) && d.date <= today)
        .map(|d| d.date)
        .collect()
}

fn next(date: NaiveDate) -> NaiveDate {
    date.checked_add_days(Days::new(1)).unwrap_or(date)
}

/// The range to read messages from: the short days and the morning after the last one, never past
/// `today`.
pub fn fill_range(dates: &[NaiveDate], today: NaiveDate) -> Option<(NaiveDate, NaiveDate)> {
    let from = *dates.iter().min()?;
    let last = *dates.iter().max()?;
    Some((from, next(last).min(today)))
}

/// A message sent on `sent` may report one of `dates`: that day, or the next morning.
pub fn reports_one_of(dates: &[NaiveDate], sent: NaiveDate) -> bool {
    dates.iter().any(|d| *d == sent || next(*d) == sent)
}

/// Short days no message was sent on (nor the day after): they need a report typed in.
pub fn uncovered(dates: &[NaiveDate], sent: &[NaiveDate]) -> Vec<NaiveDate> {
    let mut left: Vec<NaiveDate> = dates
        .iter()
        .filter(|d| !sent.contains(d) && !sent.contains(&next(**d)))
        .copied()
        .collect();
    left.sort();
    left
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Settings, calendar::summarize_month};

    fn d(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 10, day).unwrap()
    }

    #[test]
    fn short_days_and_their_messages() {
        let entry = |id: u32, day: u32, hours: f64| {
            serde_json::from_value(serde_json::json!({
                "id": id, "project": {"id": 1, "name": "ABC"}, "issue": {"id": 2},
                "user": {"id": 7, "name": "Dev"}, "activity": {"id": 9, "name": "Dev"},
                "hours": hours, "spent_on": d(day)
            }))
            .unwrap()
        };
        // Thu 1/10: full. Fri 2/10: partial. Mon 5/10: nothing. The 6th is after today.
        let summary = summarize_month(
            2026,
            10,
            vec![entry(1, 1, 8.0), entry(2, 2, 3.0)],
            &Settings::default(),
            d(5),
        )
        .unwrap();
        let short = short_days(&summary, d(5));
        assert_eq!(short, vec![d(2), d(5)]);

        assert_eq!(fill_range(&short, d(30)), Some((d(2), d(6))));
        assert_eq!(
            fill_range(&short, d(5)),
            Some((d(2), d(5))),
            "not past today"
        );
        assert_eq!(fill_range(&[], d(5)), None);

        assert!(reports_one_of(&short, d(3)), "the morning after the 2nd");
        assert!(reports_one_of(&short, d(5)));
        assert!(!reports_one_of(&short, d(4)));

        assert_eq!(uncovered(&short, &[d(3)]), vec![d(5)]);
        assert_eq!(uncovered(&short, &[d(6), d(2)]), Vec::<NaiveDate>::new());
    }
}
