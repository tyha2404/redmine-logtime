//! Recurring work (stand-up, weekly meeting): fixed hours on fixed weekdays,
//! proposed for each reported day before the report's hours are split.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::Settings;
use crate::calendar::MonthSummary;

const EPS: f64 = 1e-6;

/// One recurring task due on one day.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FixedEntry {
    /// `RecurringTask::id`.
    pub id: String,
    pub date: NaiveDate,
    pub issue_id: u32,
    pub label: String,
    pub hours: f64,
    pub activity_id: Option<u32>,
    pub comments: String,
}

/// The recurring work due on each of `days` (date, free hours): every task
/// on its weekdays, on workdays only, unless the day already has time on
/// its issue (`logged`: date, issue id). A day takes them in list order as
/// long as they fit in its free hours.
pub fn due(
    settings: &Settings,
    days: &[(NaiveDate, f64)],
    logged: &[(NaiveDate, u32)],
) -> Vec<FixedEntry> {
    let mut out = Vec::new();
    for &(date, free) in days {
        if !settings.is_workday(date) {
            continue;
        }
        let mut left = free;
        for task in &settings.recurring {
            if !task.on(date)
                || task.issue_id == 0
                || task.hours <= EPS
                || logged.contains(&(date, task.issue_id))
                || task.hours > left + EPS
            {
                continue;
            }
            left -= task.hours;
            out.push(FixedEntry {
                id: task.id.clone(),
                date,
                issue_id: task.issue_id,
                label: task.label.clone(),
                hours: task.hours,
                activity_id: task.activity_id,
                comments: task.comments.clone(),
            });
        }
    }
    out
}

/// What is still due on the days of a month up to `today`, each day taking what fits beside the time
/// it already has.
pub fn still_due(settings: &Settings, month: &MonthSummary, today: NaiveDate) -> Vec<FixedEntry> {
    month
        .days
        .iter()
        .filter(|d| d.date <= today)
        .flat_map(|d| {
            let logged: Vec<_> = d
                .entries
                .iter()
                .filter_map(|e| e.issue.as_ref().map(|i| (d.date, i.id)))
                .collect();
            due(
                settings,
                &[(d.date, settings.hours_per_day - d.hours)],
                &logged,
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RecurringTask;

    fn d(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 10, day).unwrap()
    }

    fn task(id: &str, issue: u32, hours: f64, weekdays: &[u8]) -> RecurringTask {
        RecurringTask {
            id: id.into(),
            issue_id: issue,
            label: format!("#{issue}"),
            hours,
            weekdays: weekdays.to_vec(),
            ..Default::default()
        }
    }

    fn settings(tasks: Vec<RecurringTask>) -> Settings {
        Settings {
            recurring: tasks,
            holidays: vec![d(28)],
            ..Settings::default()
        }
    }

    fn ids(found: &[FixedEntry], day: u32) -> Vec<&str> {
        found
            .iter()
            .filter(|f| f.date == d(day))
            .map(|f| f.id.as_str())
            .collect()
    }

    #[test]
    fn recurring_work_still_due() {
        // Holidays: none here, so only weekends and leave stop a day.
        let s = Settings {
            recurring: vec![task("daily", 10, 0.5, &[])],
            ..Settings::default()
        };
        let entry = |id: u32, day: u32, issue: u32, hours: f64| {
            serde_json::from_value(serde_json::json!({
                "id": id, "project": {"id": 1, "name": "ABC"}, "issue": {"id": issue},
                "user": {"id": 7, "name": "Dev"}, "activity": {"id": 9, "name": "Dev"},
                "hours": hours, "spent_on": d(day)
            }))
            .unwrap()
        };
        // Mon 26: already logged. Tue 27: the day is full. Thu 29 is after today.
        let entries = vec![entry(1, 26, 10, 0.5), entry(2, 27, 3, 8.0)];
        let month = crate::calendar::summarize_month(2026, 10, entries, &s, d(28)).unwrap();
        let due = still_due(&s, &month, d(28));
        let last_week: Vec<_> = due.iter().map(|f| f.date).filter(|x| *x >= d(26)).collect();
        assert_eq!(last_week, vec![d(28)]);
        assert!(due.iter().all(|f| f.date <= d(28)));
        assert!(due.iter().any(|f| f.date == d(1)), "earlier days count too");
    }

    #[test]
    fn due_on_its_weekdays_and_workdays_only() {
        // Mon 26 … Sun 1/11; Wed 28 is a holiday.
        let s = settings(vec![
            task("daily", 10, 0.25, &[]),
            task("sprint", 11, 1.0, &[1]),
        ]);
        let days: Vec<_> = (26..=31).map(|x| (d(x), 8.0)).collect();
        let found = due(&s, &days, &[]);
        assert_eq!(ids(&found, 26), vec!["daily", "sprint"]);
        assert_eq!(ids(&found, 27), vec!["daily"]);
        assert!(ids(&found, 28).is_empty(), "holiday");
        assert!(ids(&found, 31).is_empty(), "Saturday");
        assert_eq!(found[0].hours, 0.25);
    }

    #[test]
    fn skips_paused_logged_and_what_does_not_fit() {
        let mut paused = task("paused", 12, 1.0, &[]);
        paused.paused = true;
        let s = settings(vec![
            task("big", 10, 2.0, &[]),
            task("small", 11, 0.5, &[]),
            paused,
        ]);
        // 26: already logged on #10; 27: only 1h free, so "big" does not fit.
        let found = due(
            &s,
            &[(d(26), 8.0), (d(27), 1.0), (d(29), 0.0)],
            &[(d(26), 10)],
        );
        assert_eq!(ids(&found, 26), vec!["small"]);
        assert_eq!(ids(&found, 27), vec!["small"]);
        assert!(ids(&found, 29).is_empty());
    }
}
