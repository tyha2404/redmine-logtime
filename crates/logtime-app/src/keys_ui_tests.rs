//! Working without the mouse: shortcuts, the command palette and where the focus goes.

use gpui_kit::TestAppContext;

use crate::report_ui_tests::{TASK, analysed, analysis, machine, redmine};
use crate::test_support::{Bench, Redmine, day_id, day_id_of};

/// "1" → "cmd-1" on macOS, "ctrl-1" elsewhere.
fn main_key(key: &str) -> String {
    let main = if cfg!(target_os = "macos") {
        "cmd"
    } else {
        "ctrl"
    };
    format!("{main}-{key}")
}

fn focused(bench: &Bench, cx: &mut TestAppContext, id: &'static str) -> bool {
    bench.find(cx, id).and_then(|e| e.focused()) == Some(true)
}

/// Tab until `id` has the focus.
fn tab_to(bench: &Bench, cx: &mut TestAppContext, id: &'static str) {
    for _ in 0..40 {
        if focused(bench, cx, id) {
            return;
        }
        bench.press(cx, "tab");
    }
    panic!("Tab never reaches {id}");
}

fn selected_day(bench: &Bench, cx: &mut TestAppContext) -> u32 {
    let chosen = |d: &u32| {
        let cell = bench.find(cx, day_id(*d));
        cell.and_then(|c| c.selected()) == Some(true)
    };
    (1..=28).find(chosen).expect("a chosen day")
}

fn opened(cx: &mut TestAppContext) -> (Redmine, Bench) {
    let redmine = redmine();
    redmine.ledger();
    let bench = machine(&redmine)
        .with_agent(&analysis(Some(42)), 0)
        .open(cx);
    bench.wait_for(cx, day_id(1));
    (redmine, bench)
}

#[gpui_kit::test]
async fn keyboard_only_from_calendar_to_write(cx: &mut TestAppContext) {
    let redmine = redmine();
    let ledger = redmine.ledger();
    let bench = machine(&redmine)
        .remembers(&[TASK])
        .with_agent(&analysis(Some(42)), 0)
        .open(cx);
    bench.wait_for(cx, day_id(1));

    bench.press(cx, &main_key("2"));
    bench.type_text(cx, TASK);
    assert_eq!(bench.label(cx, "report-text"), TASK, "ready to type");
    bench.press(cx, &main_key("enter"));
    bench.wait_for(cx, "report-summary");
    assert_eq!(bench.label(cx, "report-text"), TASK, "no line was added");
    bench.until(cx, "the next step has the focus", |b, cx| {
        focused(b, cx, "report-write")
            && b.find(cx, "report-write").unwrap().disabled() != Some(true)
    });
    bench.press(cx, "enter");
    bench.wait_for(cx, "write-confirm");
    tab_to(&bench, cx, "write-ack");
    bench.press(cx, "space");
    assert!(bench.ticked(cx, "write-ack"));
    tab_to(&bench, cx, "write-confirm");
    bench.press(cx, "escape");
    assert!(!bench.has(cx, "write-confirm"));
    assert_eq!(ledger.posts(), 0, "Esc is a no");

    // Quick match, and saving the settings.
    bench.click(cx, "report-discard");
    bench.press(cx, &main_key("1"));
    bench.press(cx, &main_key("2"));
    bench.press(cx, &main_key("shift-enter"));
    bench.until(cx, "the quick match answers", |b, cx| {
        b.has(cx, "report-summary") || b.has(cx, "report-error")
    });
    bench.press(cx, &main_key(","));
    bench.click(cx, "settings-tab-work");
    bench.retype(cx, "settings-hours", "7");
    bench.press(cx, &main_key("s"));
    bench.wait_for(cx, "settings-saved");
}

#[gpui_kit::test]
async fn shortcuts_reach_every_page(cx: &mut TestAppContext) {
    let (_redmine, bench) = opened(cx);
    let pages = [
        ("2", "report"),
        ("3", "leave"),
        ("4", "history"),
        (",", "settings"),
        ("1", "calendar"),
    ];
    for (key, page) in pages {
        bench.press(cx, &main_key(key));
        let page_id = gpui_kit::SharedString::from(format!("page-{page}"));
        assert!(bench.has(cx, page_id), "{key} opens {page}");
        for (_, other) in pages {
            let nav = gpui_kit::SharedString::from(format!("nav-{other}"));
            assert_eq!(
                bench.ticked(cx, nav),
                other == page,
                "{other} while on {page}"
            );
        }
    }

    // The palette finds a command without its accents and runs it.
    bench.press(cx, &main_key("shift-p"));
    assert!(bench.has(cx, "palette-input"));
    bench.type_text(cx, "khong co lenh nay");
    assert!(bench.has(cx, "palette-empty"));
    bench.retype(cx, "palette-input", "lich su");
    bench.press(cx, "enter");
    assert!(!bench.has(cx, "palette-input"));
    assert!(bench.has(cx, "page-history"));

    // On the calendar: months and today.
    bench.press(cx, &main_key("1"));
    bench.wait_for(cx, day_id(1));
    let now = bench.label(cx, "month-title");
    bench.press(cx, "left");
    assert_ne!(bench.label(cx, "month-title"), now);
    bench.press(cx, "right");
    assert_eq!(bench.label(cx, "month-title"), now);
    bench.press(cx, "right");
    bench.press(cx, "t");
    assert_eq!(bench.label(cx, "month-title"), now);
    let today = day_id_of(crate::model::calendar::today());
    bench.wait_for(cx, today);
    assert_eq!(bench.find(cx, today).unwrap().selected(), Some(true));

    // In the grid the arrows belong to the days, and Enter goes to the chosen one.
    bench.click(cx, day_id(9));
    for (key, day) in [("right", 10), ("down", 17), ("left", 16), ("up", 9)] {
        bench.press(cx, key);
        assert_eq!(selected_day(&bench, cx), day, "{key}");
    }
    bench.press(cx, "enter");
    assert!(focused(&bench, cx, "day-report"));

    // Letters typed in a form are text.
    bench.click(cx, "day-add");
    bench.click(cx, "entry-comments");
    bench.type_text(cx, "t");
    bench.press(cx, "left");
    assert_eq!(bench.label(cx, "entry-comments"), "t");
    assert_eq!(selected_day(&bench, cx), 9);
}

#[gpui_kit::test]
async fn focus_returns_after_escape(cx: &mut TestAppContext) {
    let (_redmine, bench) = opened(cx);
    bench.press(cx, &main_key("shift-p"));
    bench.press(cx, "escape");
    assert!(!bench.has(cx, "palette-input"));
    bench.press(cx, &main_key("3"));
    assert!(bench.has(cx, "page-leave"));

    analysed(&bench, cx);
    bench.click_ready(cx, "report-write");
    bench.wait_for(cx, "write-confirm");
    bench.press(cx, &main_key("1"));
    assert!(bench.has(cx, "page-report"), "not behind a dialog");
    bench.press(cx, "escape");
    assert!(!bench.has(cx, "write-confirm"));
    bench.press(cx, &main_key("1"));
    assert!(bench.has(cx, "page-calendar"));

    // The control in use goes away with its form.
    bench.wait_for(cx, day_id(1));
    let month = bench.label(cx, "month-title");
    bench.click(cx, day_id(1));
    bench.click(cx, "day-add");
    bench.click(cx, "entry-comments");
    bench.click(cx, "entry-cancel");
    bench.press(cx, "left");
    assert_ne!(bench.label(cx, "month-title"), month);
}
