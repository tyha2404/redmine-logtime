//! The month's short days: filled from Google Chat, or with recurring work.

use gpui_kit::TestAppContext;
use serde_json::json;

use crate::report_ui_tests::{element, machine, redmine};
use crate::test_support::{Google, day_id, day_of_month};

/// Only the first of the month is a workday, so tests do not depend on today.
fn first_only() -> serde_json::Value {
    let today = chrono::Local::now().date_naive();
    let first = day_of_month(1);
    let days = first.iter_days().skip(1).take_while(|d| *d <= today);
    json!({ "holidays": days.collect::<Vec<_>>() })
}

#[gpui_kit::test]
async fn filling_short_days(cx: &mut TestAppContext) {
    let redmine = redmine();
    let ledger = redmine.ledger();
    let first = day_of_month(1);
    let google = Google::start(&[(first, "- Sửa feedback công nợ\n- Viết tài liệu API")]);
    let bench = machine(&redmine)
        .settings(first_only())
        .with_google(&google, true)
        .remembers(&["Sửa feedback công nợ"])
        .remembers_group("spaces/TEAM")
        .open_sized(cx, 1280., 1200.);
    bench.wait_for(cx, "calendar-fill");
    assert_eq!(bench.label(cx, "calendar-fill"), "Điền 1 ngày thiếu");
    bench.click(cx, "calendar-fill");
    bench.wait_for(cx, "report-summary");
    let day = first.to_string();
    assert_eq!(bench.label(cx, element("day-total", &day)), "4h / 8h");
    assert!(
        bench
            .label(cx, element("day-notes", &day))
            .contains("“Viết tài liệu API”")
    );
    assert_eq!(ledger.posts(), 0);

    bench.click_ready(cx, "report-write");
    bench.wait_for(cx, "write-confirm");
    bench.click(cx, "write-ack");
    bench.click_ready(cx, "write-confirm");
    bench.wait_for(cx, "write-close");
    assert_eq!(ledger.entries().len(), 1, "one write for all of it");
}

#[gpui_kit::test]
async fn days_without_messages_are_listed(cx: &mut TestAppContext) {
    let redmine = redmine();
    redmine.ledger();
    // No group remembered: the messages are picked by hand, for the short days.
    let google = Google::start(&[]);
    let bench = machine(&redmine)
        .settings(first_only())
        .with_google(&google, true)
        .open(cx);
    bench.wait_for(cx, "calendar-fill");
    bench.click(cx, "calendar-fill");
    bench.wait_for(cx, "chat-space");
    let first = day_of_month(1).format("%d/%m").to_string();
    assert!(bench.label(cx, "chat-range").starts_with(&first));
    bench.wait_for(cx, "chat-empty");
}

#[gpui_kit::test]
async fn recurring_work_of_the_month(cx: &mut TestAppContext) {
    let redmine = redmine();
    let ledger = redmine.ledger();
    let task = |id: &str, issue: u32, label: &str, hours: f64| json!({"id": id, "issue_id": issue, "label": label, "hours": hours, "weekdays": []});
    let recurring = [
        task("daily", 42, "#42 Họp daily", 0.5),
        task("sprint", 43, "#43 Họp sprint", 1.0),
    ];
    let mut settings = first_only();
    settings["recurring"] = json!(recurring);
    let bench = machine(&redmine)
        .settings(settings)
        .open_sized(cx, 1280., 1200.);
    bench.wait_for(cx, "calendar-recurring");
    assert_eq!(bench.label(cx, "calendar-recurring"), "Ghi 2 việc lặp lại");
    bench.click(cx, "calendar-recurring");
    assert_eq!(bench.label(cx, "rfill-count"), "Đã chọn 2/2 mục · 1.5h");
    bench.click(cx, "rfill-task-sprint");
    assert_eq!(bench.label(cx, "rfill-count"), "Đã chọn 1/2 mục · 0.5h");
    let day = day_of_month(1);
    bench.click(cx, element("rfill", &format!("rec|daily|{day}")));
    bench.click(cx, "rfill-confirm");
    assert!(!bench.has(cx, "write-confirm"), "nothing is ticked");
    bench.click(cx, element("rfill", &format!("rec|daily|{day}")));
    bench.click(cx, "rfill-confirm");
    bench.wait_for(cx, "write-confirm");
    assert_eq!(ledger.posts(), 0);
    bench.click(cx, "write-confirm");
    bench.wait_for(cx, "write-close");
    bench.click(cx, "write-close");
    assert_eq!(ledger.entries().len(), 1);
    assert_eq!(ledger.entries()[0]["comments"], "Họp daily");

    // The day panel offers what is left of its own day.
    bench.until(cx, "one is left", |b, cx| {
        b.has(cx, "calendar-recurring") && b.label(cx, "calendar-recurring") == "Ghi 1 việc lặp lại"
    });
    bench.click(cx, day_id(1));
    assert_eq!(bench.label(cx, "day-recurring"), "Ghi Họp sprint (1h)");
    bench.click(cx, "day-recurring");
    bench.wait_for(cx, "write-confirm");
}
