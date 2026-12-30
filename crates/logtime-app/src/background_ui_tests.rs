//! The app around its window: the tray, the reminder, and closing without quitting.

use std::time::{Duration, Instant};

use gpui_kit::TestAppContext;
use serde_json::json;

use crate::leaving;
use crate::model::calendar::today;
use crate::report_ui_tests::{TASK, machine, redmine};
use crate::test_support::{Bench, FakeTray, Google, Machine, Redmine};
use crate::tray::{ITEMS, Pick};

/// Reminds from the first minute of the day on.
fn always_due(redmine: &Redmine, tray: &FakeTray) -> Machine {
    machine(redmine)
        .settings(json!({"reminder_enabled": true, "reminder_time": "00:00"}))
        .with_tray(tray)
}

fn exited(cx: &mut TestAppContext) -> bool {
    cx.update(|cx| leaving::exited(cx))
}

fn a_minute(cx: &mut TestAppContext) {
    cx.executor().advance_clock(Duration::from_secs(61));
    cx.run_until_parked();
}

fn wait(cx: &mut TestAppContext, what: &str, done: impl Fn(&mut TestAppContext) -> bool) {
    let start = Instant::now();
    while !done(cx) {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "timed out: {what}"
        );
        std::thread::sleep(Duration::from_millis(10));
        cx.run_until_parked();
    }
}

/// A minute passes and the reminder comes.
fn reminded(cx: &mut TestAppContext) {
    a_minute(cx);
    wait(cx, "a reminder", |cx| {
        !cx.shown_system_notifications().is_empty()
    });
    assert_eq!(cx.shown_system_notifications().len(), 1);
}

/// A minute passes, and the hours it asks Redmine for are back.
fn checked(redmine: &Redmine, cx: &mut TestAppContext) {
    let before = redmine.asked("/time_entries.json");
    a_minute(cx);
    wait(cx, "the hours are asked", |_| {
        redmine.asked("/time_entries.json") > before
    });
    for _ in 0..30 {
        std::thread::sleep(Duration::from_millis(10));
        cx.run_until_parked();
    }
}

fn tray_says(tray: &FakeTray, bench: &Bench, cx: &mut TestAppContext, line: &str) {
    bench.until(cx, line, |_, _| tray.line().starts_with(line));
}

#[gpui_kit::test]
async fn remind_then_open_from_the_tray(cx: &mut TestAppContext) {
    let redmine = redmine();
    let ledger = redmine.ledger();
    let tray = FakeTray::default();
    let bench = always_due(&redmine, &tray).open(cx);
    bench.wait_for(cx, "calendar-fill");
    bench.shut(cx);
    assert!(!exited(cx), "it waits for the reminder");

    reminded(cx);
    let shown = cx.shown_system_notifications();
    assert_eq!(shown[0].title.as_ref(), "Chưa log đủ giờ");
    assert!(shown[0].body.contains("Hôm nay mới log 0h trên 8h."));

    tray.pick(Pick::LogToday, cx);
    let bench = bench.reopened(cx);
    bench.wait_for(cx, "report-text");
    assert_eq!(bench.label(cx, "day-title"), crate::fmt::day_long(today()));
    // The keyboard is in the report already.
    bench.type_text(cx, TASK);
    assert_eq!(bench.label(cx, "report-text"), TASK);
    assert_eq!(ledger.posts(), 0);
}

#[gpui_kit::test]
async fn closing_hides_only_with_reminders(cx: &mut TestAppContext) {
    let redmine = redmine();
    redmine.ledger();
    let tray = FakeTray::default();
    let bench = always_due(&redmine, &tray).open(cx);
    bench.wait_for(cx, "calendar-fill");
    // Something typed for the day, in both kinds of form.
    bench.click(cx, "day-add");
    bench.retype(cx, "entry-comments", "Họp với khách");
    bench.click(cx, "nav-report");
    bench.wait_for(cx, "report-text");
    bench.click(cx, "report-text");
    bench.type_text(cx, TASK);
    bench.shut(cx);
    assert!(!exited(cx));

    tray.pick(Pick::Open, cx);
    let bench = bench.reopened(cx);
    assert_eq!(
        bench.label(cx, "report-text"),
        TASK,
        "the same page, as it was"
    );
    bench.click(cx, "nav-calendar");
    bench.wait_for(cx, "entry-comments");
    assert_eq!(bench.label(cx, "entry-comments"), "Họp với khách");
    // Open already: only brought to the front.
    tray.pick(Pick::Open, cx);
    assert_eq!(cx.update(|cx| cx.windows().len()), 1);

    // Without the reminder there is nothing to wait for.
    bench.click(cx, "nav-settings");
    bench.click(cx, "settings-tab-app");
    bench.click(cx, "settings-reminder");
    bench.click(cx, "settings-save");
    bench.wait_for(cx, "settings-saved");
    bench.shut(cx);
    assert!(exited(cx));
}

#[gpui_kit::test]
async fn the_tray_never_writes(cx: &mut TestAppContext) {
    let redmine = redmine();
    let ledger = redmine.ledger();
    let tray = FakeTray::default();
    let bench = always_due(&redmine, &tray).open(cx);
    tray_says(&tray, &bench, cx, "Hôm nay 0h / 8h");
    let texts: Vec<_> = ITEMS.iter().map(|(_, text)| *text).collect();
    let wanted = [
        "Ghi logtime hôm nay…",
        "Khớp nhanh từ Google Chat",
        "Mở Redmine Logtime",
        "Thoát",
    ];
    assert_eq!(texts, wanted);

    // Once a day, however long the app runs.
    reminded(cx);
    let asked = redmine.asked("/time_entries.json");
    a_minute(cx);
    a_minute(cx);
    assert_eq!(cx.shown_system_notifications().len(), 1);
    assert_eq!(redmine.asked("/time_entries.json"), asked);

    for pick in [Pick::LogToday, Pick::QuickMatch, Pick::Open] {
        tray.pick(pick, cx);
        bench.frame(cx);
    }
    assert_eq!(ledger.posts(), 0);

    // A write shows in the menu at once.
    bench.wait_for(cx, "chat-cancel");
    bench.click(cx, "chat-cancel");
    bench.click(cx, "day-report-close");
    bench.click(cx, "day-add");
    bench.click(cx, "entry-issue");
    bench.type_text(cx, "cong no");
    bench.wait_for(cx, "entry-issue-pick-42");
    bench.click(cx, "entry-issue-pick-42");
    bench.retype(cx, "entry-hours", "3");
    bench.click(cx, "entry-submit");
    bench.wait_for(cx, "write-confirm");
    bench.click_ready(cx, "write-confirm");
    bench.wait_for(cx, "write-close");
    tray_says(&tray, &bench, cx, "Hôm nay 3h / 8h");

    tray.pick(Pick::Quit, cx);
    bench.frame(cx);
    assert!(exited(cx));
}

#[gpui_kit::test]
async fn no_reminder_when_off_or_nothing_is_missing(cx: &mut TestAppContext) {
    let full = redmine();
    // Monday to today, all full.
    let week = (0..7).map(|n| (today() - chrono::Days::new(n), 42, 8.0));
    full.entries_on(&week.collect::<Vec<_>>());
    let tray = FakeTray::default();
    let _bench = always_due(&full, &tray).open(cx);
    checked(&full, cx);
    assert!(
        cx.shown_system_notifications().is_empty(),
        "nothing is missing"
    );

    let short = redmine();
    short.ledger();
    let off = always_due(&short, &tray).settings(json!({"reminder_enabled": false}));
    let bench = off.open(cx);
    bench.wait_for(cx, "calendar-fill");
    let asked = short.asked("/time_entries.json");
    a_minute(cx);
    assert_eq!(short.asked("/time_entries.json"), asked);
    assert!(cx.shown_system_notifications().is_empty(), "turned off");
}

#[gpui_kit::test]
async fn no_tray_means_closing_quits(cx: &mut TestAppContext) {
    let redmine = redmine();
    redmine.ledger();
    let bench = always_due(&redmine, &FakeTray::broken()).open(cx);
    bench.wait_for(cx, "calendar-fill");
    reminded(cx);
    bench.shut(cx);
    assert!(exited(cx), "there would be no way back to it");
}

#[gpui_kit::test]
async fn tray_shortcuts_respect_the_day(cx: &mut TestAppContext) {
    let done = redmine();
    done.entries_on(&[(today(), 42, 8.0)]);
    let tray = FakeTray::default();
    let bench = always_due(&done, &tray).open(cx);
    bench.click(cx, "nav-history");
    for pick in [Pick::LogToday, Pick::QuickMatch] {
        tray.pick(pick, cx);
        bench.wait_for(cx, "day-said");
        assert!(bench.label(cx, "day-said").contains("đã log đủ giờ"));
        assert!(!bench.has(cx, "report-text"));
    }

    // Room left: today's messages are matched, after what was typed already.
    let short = redmine();
    let ledger = short.ledger();
    let google = Google::start(&[(today(), TASK)]);
    let bench = always_due(&short, &tray)
        .with_google(&google, true)
        .remembers(&[TASK])
        .remembers_group("spaces/TEAM")
        .open_sized(cx, 1280., 1400.);
    bench.wait_for(cx, "calendar-fill");
    tray.pick(Pick::LogToday, cx);
    bench.wait_for(cx, "report-text");
    bench.type_text(cx, "Việc gõ tay");
    tray.pick(Pick::QuickMatch, cx);
    bench.wait_for(cx, "report-write");
    let text = bench.label(cx, "report-text");
    assert!(
        text.starts_with("Việc gõ tay") && text.ends_with(TASK),
        "{text}"
    );
    assert_eq!(ledger.posts(), 0);

    // No group remembered: the messages are picked by hand.
    let short = redmine();
    short.ledger();
    let google = Google::start(&[(today(), TASK)]);
    let bench = always_due(&short, &tray)
        .with_google(&google, true)
        .open(cx);
    bench.wait_for(cx, "calendar-fill");
    tray.pick(Pick::QuickMatch, cx);
    bench.wait_for(cx, "chat-space");
}

/// The window goes while a write is on its way: the write ends, and nothing is left to send twice.
#[gpui_kit::test]
async fn a_write_goes_on_without_the_window(cx: &mut TestAppContext) {
    for reopen_first in [false, true] {
        let redmine = redmine();
        let ledger = redmine.ledger();
        let tray = FakeTray::default();
        let bench = always_due(&redmine, &tray).open_sized(cx, 1280., 1200.);
        bench.wait_for(cx, "day-add");
        bench.click(cx, "day-add");
        bench.click(cx, "entry-issue");
        bench.type_text(cx, "cong no");
        bench.wait_for(cx, "entry-issue-pick-42");
        bench.click(cx, "entry-issue-pick-42");
        bench.retype(cx, "entry-hours", "3");
        bench.click(cx, "entry-submit");
        bench.wait_for(cx, "write-confirm");
        ledger.slow(Duration::from_millis(700));
        bench.click_ready(cx, "write-confirm");
        assert!(!bench.close(cx), "it asks first");
        assert_eq!(bench.label(cx, "quit-leave"), "Vẫn đóng");
        bench.click_away(cx, "quit-leave");
        assert!(!exited(cx) && cx.update(|cx| cx.windows().is_empty()));

        let written = |_: &mut TestAppContext| ledger.entries().len() == 1;
        if !reopen_first {
            wait(cx, "the write ends", written);
            wait(cx, "the menu shows it", |_| {
                tray.line().starts_with("Hôm nay 3h")
            });
        }
        tray.pick(Pick::Open, cx);
        let bench = bench.reopened(cx);
        bench.until(cx, "the form is done with", |bench, cx| {
            ledger.entries().len() == 1 && bench.has(cx, "day-add")
        });
        assert_eq!(ledger.posts(), 1);
        bench.shut(cx);
    }
}

#[gpui_kit::test]
async fn ending_from_the_dock_asks_first(cx: &mut TestAppContext) {
    let redmine = redmine();
    let ledger = redmine.ledger();
    let tray = FakeTray::default();
    let bench = always_due(&redmine, &tray).open_sized(cx, 1280., 1200.);
    let system = cx.update(leaving::ending);
    assert!(system.may_end(), "nothing to lose: log out goes on");

    // Settings that are not saved.
    bench.click(cx, "nav-settings");
    bench.click(cx, "settings-tab-app");
    bench.click(cx, "settings-start-at-login");
    assert!(!system.may_end());
    bench.wait_for(cx, "quit-leave");
    assert_eq!(bench.label(cx, "quit-leave"), "Vẫn thoát");
    // Asked again meanwhile: still no, and one question.
    assert!(!system.may_end());
    bench.frame(cx);
    bench.click(cx, "quit-stay");
    bench.click(cx, "settings-start-at-login");
    bench.frame(cx);
    assert!(system.may_end(), "back to what is saved");

    // A write.
    bench.click(cx, "nav-calendar");
    bench.wait_for(cx, "day-add");
    bench.click(cx, "day-add");
    bench.click(cx, "entry-issue");
    bench.type_text(cx, "cong no");
    bench.wait_for(cx, "entry-issue-pick-42");
    bench.click(cx, "entry-issue-pick-42");
    bench.retype(cx, "entry-hours", "3");
    bench.click(cx, "entry-submit");
    bench.wait_for(cx, "write-confirm");
    ledger.slow(Duration::from_millis(1500));
    bench.click_ready(cx, "write-confirm");
    assert!(!system.may_end());
    bench.wait_for(cx, "quit-leave");
    assert!(!exited(cx));
    // The user agrees: the app ends itself, and the system may.
    bench.click(cx, "quit-leave");
    assert!(exited(cx) && system.may_end());
}
