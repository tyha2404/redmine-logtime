use std::time::Duration;

use chrono::{Datelike as _, Months, NaiveDate};
use gpui_kit::{TestAppContext, px};
use serde_json::json;

use crate::test_support::{Bench, Machine, Redmine, day_id, day_id_of, day_of_month};

/// A connected app on a machine where every day is a workday, so no test depends on the weekday.
fn open(redmine: &Redmine, cx: &mut TestAppContext) -> Bench {
    Machine::new()
        .configured_for(&redmine.url())
        .settings(
            json!({"workdays": [1, 2, 3, 4, 5, 6, 7], "holidays": [day_of_month(3).to_string()]}),
        )
        .open(cx)
}

fn redmine_with_issue() -> Redmine {
    let redmine = Redmine::start();
    redmine.user();
    redmine.issues(&[(42, "Sửa feedback công nợ", None)]);
    redmine
}

fn last_month() -> NaiveDate {
    day_of_month(1).checked_sub_months(Months::new(1)).unwrap()
}

#[gpui_kit::test]
async fn another_month_loads_before_it_shows(cx: &mut TestAppContext) {
    let redmine = redmine_with_issue();
    let entry = |n: u32, day: NaiveDate, hours: f64| {
        json!({
            "id": n, "project": {"id": 1, "name": "Dự án thử"}, "issue": {"id": 42}, "user": {"id": 5},
            "activity": {"id": 9}, "hours": hours, "spent_on": day.to_string(),
        })
    };
    let now = json!({"time_entries": [entry(1, day_of_month(1), 8.0), entry(2, day_of_month(2), 3.0)], "total_count": 2});
    redmine.answer_once("/time_entries.json", 200, now);
    let none = json!({"time_entries": [], "total_count": 0});
    redmine.answer_after("/time_entries.json", 200, none, Duration::from_millis(1500));

    let bench = open(&redmine, cx);
    bench.wait_for(cx, day_id(1));
    assert_eq!(bench.label(cx, day_id(1)), "Ngày 1: 8h, Đủ giờ");
    assert_eq!(bench.label(cx, day_id(2)), "Ngày 2: 3h, Thiếu giờ");
    assert_eq!(bench.label(cx, day_id(3)), "Ngày 3: 0h, Ngày lễ");

    bench.click(cx, "month-prev");
    assert!(
        bench.has(cx, "calendar-loading"),
        "another month is loading"
    );
    assert!(!bench.has(cx, "month-empty"), "loading is not empty");
    assert!(!bench.has(cx, day_id(1)), "the month left behind is gone");

    let first = last_month();
    bench.wait_for(cx, day_id_of(first));
    assert!(!bench.has(cx, "calendar-loading"));
    assert_eq!(
        bench.label(cx, "month-title"),
        format!("Tháng {}, {}", first.month(), first.year())
    );
}

#[gpui_kit::test]
async fn jump_to_what_is_missing(cx: &mut TestAppContext) {
    let redmine = redmine_with_issue();
    let first = last_month();
    let second = first.with_day(2).unwrap();
    redmine.entries_on(&[(first, 42, 8.0), (second, 42, 3.0)]);

    let bench = open(&redmine, cx);
    bench.wait_for(cx, "month-empty");
    assert!(
        bench.label(cx, "month-empty").contains("Chọn một ngày"),
        "it says how to add the first entry"
    );
    assert!(bench.has(cx, "day-empty"), "today has nothing either");

    bench.click(cx, "month-prev");
    bench.wait_for(cx, day_id_of(first));
    assert!(
        bench.label(cx, "stat-logged").starts_with("Đã log 11h / "),
        "{}",
        bench.label(cx, "stat-logged")
    );
    assert!(
        bench.label(cx, "stat-missing").starts_with("Còn thiếu "),
        "{}",
        bench.label(cx, "stat-missing")
    );
    assert!(
        bench.label(cx, ("week", 0usize)).starts_with("Tuần: "),
        "{}",
        bench.label(cx, ("week", 0usize))
    );

    bench.click(cx, "stat-missing");
    assert!(
        bench
            .label(cx, "day-title")
            .ends_with(&second.format("%d/%m").to_string()),
        "{}",
        bench.label(cx, "day-title")
    );

    bench.click(cx, "month-title");
    bench.wait_for(cx, ("month-pick", 1usize));
    bench.click(cx, ("month-pick", 1usize));
    bench.until(cx, "January", |b, cx| {
        b.label(cx, "month-title").starts_with("Tháng 1, ")
    });
    bench.click(cx, "today");
    let now = day_of_month(1);
    bench.until(cx, "back to this month", |b, cx| {
        b.label(cx, "month-title") == format!("Tháng {}, {}", now.month(), now.year())
    });
}

#[gpui_kit::test]
async fn the_grid_columns_line_up(cx: &mut TestAppContext) {
    let redmine = redmine_with_issue();
    redmine.entries(&[]);
    let bench = open(&redmine, cx);
    bench.wait_for(cx, "month-empty");

    // A month with blank cells before its first day.
    let year = day_of_month(1).year();
    let month = (1..=12)
        .find(|m| NaiveDate::from_ymd_opt(year, *m, 1).unwrap().weekday() != chrono::Weekday::Mon)
        .unwrap();
    bench.click(cx, "month-title");
    bench.click(cx, ("month-pick", month as usize));
    let day = |d: u32| day_id_of(NaiveDate::from_ymd_opt(year, month, d).unwrap());
    bench.wait_for(cx, day(1));

    let cell = |cx: &mut TestAppContext, d: u32| bench.find(cx, day(d)).unwrap().bounds();
    let first = cell(cx, 1);
    for later in [8, 15, 22] {
        let same_weekday = cell(cx, later);
        assert!(
            (same_weekday.left() - first.left()).abs() < px(1.),
            "day {later}: {same_weekday:?} vs {first:?}"
        );
        assert!(
            (same_weekday.size.width - first.size.width).abs() < px(1.),
            "day {later}: {same_weekday:?}"
        );
    }
}

#[gpui_kit::test]
async fn a_failed_month_can_be_retried(cx: &mut TestAppContext) {
    let redmine = redmine_with_issue();
    redmine.answer_once("/time_entries.json", 500, json!({}));
    redmine.entries(&[(1, 42, 8.0)]);
    let bench = open(&redmine, cx);

    bench.wait_for(cx, "calendar-error");
    assert!(
        bench.label(cx, "calendar-error").contains("thử lại"),
        "{}",
        bench.label(cx, "calendar-error")
    );
    assert!(
        !bench.has(cx, "month-empty"),
        "an error is not an empty month"
    );
    bench.click(cx, "calendar-retry");
    bench.wait_for(cx, day_id(1));
    assert!(!bench.has(cx, "calendar-error"));
}

#[gpui_kit::test]
async fn a_failed_month_leads_to_settings(cx: &mut TestAppContext) {
    let redmine = redmine_with_issue();
    redmine.answer("/time_entries.json", 401, json!({}));
    let bench = open(&redmine, cx);

    bench.wait_for(cx, "calendar-error");
    bench.click(cx, "calendar-open-settings");
    bench.wait_for(cx, "page-settings");
}

#[gpui_kit::test]
async fn the_window_size_is_remembered(cx: &mut TestAppContext) {
    let redmine = redmine_with_issue();
    redmine.entries(&[]);
    let machine = Machine::new().configured_for(&redmine.url());
    let bench = machine.open(cx);
    bench.wait_for(cx, "nav-calendar");

    bench.resize(cx, 900., 600.);

    bench.until(cx, "the new size is written", |_, _| {
        logtime_config::UiState::load(&machine.paths())
            .window
            .is_some_and(|w| (w.width, w.height) == (900., 600.))
    });
}

#[gpui_kit::test]
async fn a_full_day_is_read_only(cx: &mut TestAppContext) {
    let redmine = redmine_with_issue();
    redmine.entries(&[(1, 42, 8.0), (2, 42, 3.0)]);
    let bench = open(&redmine, cx);
    bench.wait_for(cx, day_id(1));

    bench.click(cx, day_id(2));
    for button in ["day-report", "day-add", "day-leave"] {
        assert!(bench.has(cx, button), "a short workday offers {button}");
    }
    bench.click(cx, day_id(1));
    for button in ["day-report", "day-add", "day-leave"] {
        assert!(!bench.has(cx, button), "a full day offers no {button}");
    }
    // Day 3 is a holiday: work can be logged, leave makes no sense.
    bench.click(cx, day_id(3));
    assert!(bench.has(cx, "day-add"));
    assert!(!bench.has(cx, "day-leave"));
}

/// Every action of a short day opens its own form, in place of the actions.
#[gpui_kit::test]
async fn every_day_action_opens_its_form(cx: &mut TestAppContext) {
    let redmine = redmine_with_issue();
    redmine.entries(&[]);
    let bench = open(&redmine, cx);
    bench.wait_for(cx, day_id(1));

    bench.click(cx, day_id(1));
    bench.click(cx, "day-leave");
    assert!(
        bench.has(cx, "leave-none"),
        "no kind of leave in Settings yet"
    );
    assert!(!bench.has(cx, "day-leave"));
}

/// At the minimum size a cell has room for one line: the number and the hours, both whole.
#[gpui_kit::test]
async fn small_cells_stay_readable(cx: &mut TestAppContext) {
    let redmine = redmine_with_issue();
    redmine.entries(&[(1, 42, 8.0)]);
    let bench = Machine::new()
        .configured_for(&redmine.url())
        .open_sized(cx, 800., 500.);
    bench.wait_for(cx, day_id(1));

    for d in 1..=28u32 {
        let (_, number) = day_id(d);
        let cell = bench.find(cx, day_id(d)).unwrap().bounds();
        let note = bench
            .find(cx, ("day-note", number))
            .expect("the hours of the day");
        let inside = note.bounds();
        assert!(
            inside.bottom() <= cell.bottom() && inside.top() >= cell.top(),
            "day {d}: {inside:?} in {cell:?}"
        );
        assert!(
            note.label().unwrap().ends_with('h'),
            "day {d}: {:?}",
            note.label()
        );
    }
    let top =
        |cx: &mut TestAppContext, id: &'static str| bench.find(cx, id).unwrap().bounds().top();
    assert_eq!(
        top(cx, "stat-logged"),
        top(cx, "stat-ahead"),
        "the totals keep to one row"
    );
}

/// A small cell drops the status words, but a holiday must still read as one.
#[gpui_kit::test]
async fn a_holiday_keeps_its_tag_in_a_small_cell(cx: &mut TestAppContext) {
    let redmine = redmine_with_issue();
    redmine.entries(&[]);
    let holiday = json!({ "holidays": [day_of_month(3).to_string()] });
    let bench = Machine::new()
        .configured_for(&redmine.url())
        .settings(holiday)
        .open_sized(cx, 800., 500.);
    bench.wait_for(cx, day_id(3));

    assert_eq!(bench.label(cx, ("day-note", day_id(3).1)), "Lễ 0h");
    assert_eq!(bench.label(cx, ("day-note", day_id(1).1)), "0h");
}

#[gpui_kit::test]
async fn refresh_and_who_am_i(cx: &mut TestAppContext) {
    let redmine = redmine_with_issue();
    redmine.answer_once(
        "/time_entries.json",
        200,
        json!({"time_entries": [], "total_count": 0}),
    );
    redmine.entries(&[(1, 42, 8.0)]);

    let bench = open(&redmine, cx);
    bench.wait_for(cx, "month-empty");
    bench.click(cx, "refresh");
    bench.until(cx, "the new entry", |b, cx| {
        b.label(cx, day_id(1)).starts_with("Ngày 1: 8h")
    });

    let host = redmine.url().replace("http://", "");
    assert_eq!(bench.label(cx, "status-host"), host);
    assert_eq!(
        bench.label(cx, "status-version"),
        format!("Logtime {}", crate::APP_VERSION)
    );
    bench.wait_for(cx, "me");
    assert_eq!(bench.label(cx, "me"), format!("AD, A Dev trên {host}"));
}

#[gpui_kit::test]
async fn a_day_fills_with_its_hours(cx: &mut TestAppContext) {
    let redmine = redmine_with_issue();
    redmine.entries(&[(1, 42, 2.0), (2, 42, 4.0), (3, 42, 8.0), (4, 42, 10.0)]);
    for (width, height) in [(1280., 800.), (800., 500.)] {
        let bench = Machine::new()
            .configured_for(&redmine.url())
            .open_sized(cx, width, height);
        bench.wait_for(cx, day_id(1));
        for (day, share) in [(1, 0.25), (2, 0.5), (3, 1.0), (4, 1.0)] {
            let cell = bench.find(cx, day_id(day)).unwrap().bounds();
            let fill = bench
                .find(cx, ("day-fill", day_id(day).1))
                .expect("a day with hours is filled")
                .bounds();
            let wanted = cell.size.height * share;
            assert!(
                (fill.size.height - wanted).abs() < px(2.5),
                "day {day}: {fill:?} in {cell:?}"
            );
            assert!(
                (fill.bottom() - cell.bottom()).abs() < px(1.5),
                "from the bottom"
            );
            assert!((fill.size.width - cell.size.width).abs() < px(2.5));
        }
        assert!(!bench.has(cx, ("day-fill", day_id(5).1)), "nothing logged");
        // The fill does not take the click.
        bench.click(cx, day_id(2));
        assert_eq!(bench.find(cx, day_id(2)).unwrap().selected(), Some(true));
    }
}
