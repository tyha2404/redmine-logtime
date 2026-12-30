//! The smallest window, long names, and buttons that are only a picture.

use gpui_kit::{ElementId, TestAppContext};
use serde_json::{Value, json};

use crate::report_ui_tests::{analysed, element, machine, redmine};
use crate::test_support::{Bench, day_id, day_of_month};

const WIDTH: f32 = 800.;
const HEIGHT: f32 = 500.;

/// `id` is whole, inside the window.
fn assert_fits(bench: &Bench, cx: &mut TestAppContext, id: impl Into<ElementId>) {
    let id = id.into();
    let found = bench.find(cx, id.clone());
    let found = found.unwrap_or_else(|| panic!("no {id:?}"));
    let at = found.bounds();
    assert!(found.visible(), "{id:?} is hidden: {at:?}");
    let inside = f32::from(at.left()) >= 0. && f32::from(at.top()) >= 0.;
    let inside = inside && f32::from(at.right()) <= WIDTH && f32::from(at.bottom()) <= HEIGHT;
    assert!(inside, "{id:?} is outside: {at:?}");
}

/// `count` tasks named after `name`, all on the first of the month.
fn many(count: usize, name: &str) -> Value {
    let day = day_of_month(1);
    let tasks = (0..count).map(|n| {
        json!({"key": format!("t{n}"), "text": format!("{name} {n}"), "parent_issue_id": 42,
               "parent_confidence": 0.9, "existing_subtask_id": null,
               "days": [{"date": day, "weight": 1.0}]})
    });
    json!({"period_from": day, "period_to": day, "leave": [], "questions": [],
           "tasks": tasks.collect::<Vec<_>>()})
}

#[gpui_kit::test]
async fn everything_fits_800_by_500(cx: &mut TestAppContext) {
    let redmine = redmine();
    redmine.ledger();
    let bench = machine(&redmine)
        .with_agent(&many(14, "Việc"), 0)
        .open_sized(cx, WIDTH, HEIGHT);
    bench.wait_for(cx, day_id(1));
    let frame = [
        "nav-calendar",
        "nav-report",
        "nav-leave",
        "nav-history",
        "nav-settings",
        "status-host",
        "status-version",
    ];
    let pages: [(&'static str, &[&'static str]); 5] = [
        (
            "nav-calendar",
            &[
                "month-prev",
                "today",
                "refresh",
                "day-report",
                "day-add",
                "day-leave",
            ],
        ),
        ("nav-leave", &["leave-open-settings"]),
        ("nav-history", &["history-refresh", "history-start"]),
        ("nav-settings", &["settings-tab-app", "settings-test"]),
        (
            "nav-report",
            &[
                "report-text",
                "report-analyze",
                "report-quick",
                "report-chat",
            ],
        ),
    ];
    for (nav, buttons) in pages {
        bench.click(cx, nav);
        bench.wait_for(cx, buttons[buttons.len() - 1]);
        for id in frame.iter().chain(buttons) {
            assert_fits(&bench, cx, *id);
        }
    }

    // A form of the side panel is reached by scrolling the panel alone.
    bench.click(cx, "nav-calendar");
    bench.wait_for(cx, day_id(1));
    bench.click(cx, day_id(1));
    bench.click(cx, "day-add");
    bench.scroll(cx, "day-panel", -3000.);
    for id in ["entry-submit", "today", "nav-settings"] {
        assert_fits(&bench, cx, id);
    }

    // A long result, then its long confirmation: the main button stays.
    analysed(&bench, cx);
    assert_fits(&bench, cx, "report-write");
    bench.click_ready(cx, "report-write");
    bench.wait_for(cx, "write-confirm");
    let answers = ["write-title", "write-ack", "write-cancel", "write-confirm"];
    for id in answers {
        assert_fits(&bench, cx, id);
    }
    bench.click(cx, "write-preview");
    bench.wait_for(cx, "write-requests");
    for id in answers {
        assert_fits(&bench, cx, id);
    }
}

#[gpui_kit::test]
async fn icons_are_named_and_long_names_cut(cx: &mut TestAppContext) {
    let long = "Sửa giao diện báo cáo công nợ của khách hàng ".repeat(5);
    let redmine = redmine();
    redmine.issue_book().add(77, &long, Some(42));
    redmine.logged(&[(day_of_month(1), 77, 2.0, "Việc cũ")]);
    let bench = machine(&redmine)
        .with_agent(&many(1, &long), 0)
        .open_sized(cx, WIDTH, HEIGHT);
    bench.wait_for(cx, day_id(1));

    let (main, left, right) = if cfg!(target_os = "macos") {
        ("⌘", "←", "→")
    } else {
        ("Ctrl+", "Left", "Right")
    };
    let named = [
        ("nav-calendar", "Lịch tháng", format!("{main}1")),
        ("nav-report", "Ghi logtime", format!("{main}2")),
        ("nav-leave", "Ngày nghỉ", format!("{main}3")),
        ("nav-history", "Lịch sử ghi", format!("{main}4")),
        ("nav-settings", "Cài đặt", format!("{main},")),
        ("month-prev", "Tháng trước", left.into()),
        ("month-next", "Tháng sau", right.into()),
    ];
    for (id, name, keys) in named {
        let button = bench.find(cx, id).unwrap();
        assert_eq!(button.label(), Some(name));
        let tip = format!("{name} ({keys})");
        assert_eq!(button.description(), Some(tip.as_str()));
    }

    bench.click(cx, day_id(1));
    bench.wait_for(cx, element("rename", "600"));
    assert_fits(&bench, cx, element("rename", "600"));
    let card = bench.find(cx, ("entry", 600usize)).unwrap().bounds();
    assert!(
        f32::from(card.size.height) < 130.,
        "one line each: {card:?}"
    );

    analysed(&bench, cx);
    let row = format!("t0|{}", day_of_month(1));
    bench.scroll(cx, "page-report", -3000.);
    assert_fits(&bench, cx, element("hours", &row));
    let line = bench.find(cx, element("line", &row)).unwrap().bounds();
    assert!(f32::from(line.size.height) < 90., "cut: {line:?}");
    let task = bench.find(cx, element("task", &row)).unwrap().bounds();
    assert!(f32::from(task.right()) <= WIDTH, "{task:?}");
}

#[gpui_kit::test]
async fn sections_fill_the_page(cx: &mut TestAppContext) {
    let redmine = redmine();
    redmine.ledger();
    let bench = machine(&redmine).open_sized(cx, 1280., 800.);
    bench.wait_for(cx, day_id(1));
    let near = |a: gpui_kit::Pixels, b: gpui_kit::Pixels| (f32::from(a) - f32::from(b)).abs() < 2.;
    let at = |cx: &mut TestAppContext, id: &'static str| {
        let found = bench.find(cx, id);
        found.unwrap_or_else(|| panic!("no {id}")).bounds()
    };

    // The figures of the month reach the end of the grid under them.
    let week = bench.find(cx, ("week", 0usize)).unwrap().bounds();
    let last = at(cx, "stat-ahead");
    assert!(near(last.right(), week.right()), "{last:?} above {week:?}");

    // Before there is a result, the report takes the height that is left.
    bench.click(cx, "nav-report");
    bench.wait_for(cx, "report-text");
    let (page, text) = (at(cx, "page-report"), at(cx, "report-text"));
    let tools = at(cx, "report-analyze");
    assert!(
        near(tools.bottom(), page.bottom() - gpui_kit::px(12.)),
        "{tools:?} in {page:?}"
    );
    assert!(text.size.height > gpui_kit::px(400.), "{text:?}");

    bench.click(cx, "nav-history");
    bench.wait_for(cx, "history-none");
    let (page, none) = (at(cx, "page-history"), at(cx, "history-none"));
    assert!(
        near(none.bottom(), page.bottom() - gpui_kit::px(12.)),
        "{none:?} in {page:?}"
    );

    // The cards reach the end of the page, and a list is as wide as its label's column.
    bench.click(cx, "nav-settings");
    for tab in ["settings-tab-account", "settings-tab-app"] {
        bench.click(cx, tab);
        let page = at(cx, "page-settings");
        let cards = (0..9).filter_map(|n| bench.find(cx, ("settings-card", n as usize)));
        let low = cards
            .map(|card| card.bounds().bottom())
            .max_by(|a, b| f32::from(*a).total_cmp(&f32::from(*b)));
        let low = low.unwrap();
        assert!(
            low > page.bottom() - gpui_kit::px(30.),
            "{tab}: {low:?} in {page:?}"
        );
    }
    bench.click(cx, "settings-tab-ai");
    let list = at(cx, "settings-activity");
    assert!(list.size.width > gpui_kit::px(240.), "{list:?}");
}
