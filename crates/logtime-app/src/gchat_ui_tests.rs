//! Reports taken from Google Chat.

use chrono::Days;
use gpui_kit::TestAppContext;

use crate::report_ui_tests::{machine, redmine};
use crate::test_support::Google;

fn today() -> chrono::NaiveDate {
    chrono::Local::now().date_naive()
}

#[gpui_kit::test]
async fn chat_messages_become_the_report(cx: &mut TestAppContext) {
    let redmine = redmine();
    let google = Google::start(&[
        (today(), "Sửa feedback công nợ"),
        (today(), "Ăn trưa không?"),
    ]);
    let bench = machine(&redmine).with_google(&google, true).open(cx);
    bench.click(cx, "nav-report");
    bench.click(cx, "report-chat");
    bench.wait_for(cx, "chat-space");
    bench.until(cx, "the groups are read", |b, cx| {
        b.label(cx, "chat-space") == "An toàn"
    });
    bench.click(cx, "chat-space");
    bench.click(cx, "chat-space-1");
    bench.wait_for(cx, ("chat-message", 1usize));
    bench.click(cx, ("chat-message", 1usize));
    assert_eq!(bench.label(cx, "chat-insert"), "Đưa 1 tin vào báo cáo");
    bench.click(cx, "chat-insert");
    let text = bench.label(cx, "report-text");
    assert!(
        text.starts_with("[Gửi lúc ") && text.ends_with("Sửa feedback công nợ"),
        "{text}"
    );
    assert!(!text.contains("Ăn trưa"));

    // The same messages again: only the one not there yet is added.
    bench.click(cx, "report-chat");
    bench.wait_for(cx, ("chat-message", 1usize));
    bench.click(cx, "chat-insert");
    let text = bench.label(cx, "report-text");
    assert_eq!(text.matches("Sửa feedback công nợ").count(), 1, "{text}");
    assert!(text.contains("Ăn trưa"));
    let said = bench.label(cx, "report-note");
    assert!(
        said.contains("Đã đưa 1 tin") && said.contains("bỏ 1 tin đã có"),
        "{said}"
    );
}

#[gpui_kit::test]
async fn the_group_chosen_last_is_remembered(cx: &mut TestAppContext) {
    let redmine = redmine();
    let google = Google::start(&[(today(), "Sửa feedback công nợ")]);
    google.slow_first_group(std::time::Duration::from_millis(600));
    let bench = machine(&redmine).with_google(&google, true).open(cx);
    bench.click(cx, "nav-report");
    bench.click(cx, "report-chat");
    bench.until(cx, "the groups are read", |b, cx| {
        b.has(cx, "chat-space") && b.label(cx, "chat-space") == "An toàn"
    });
    // Another group, before the first one answered.
    bench.click(cx, "chat-space");
    bench.click(cx, "chat-space-1");
    bench.wait_for(cx, ("chat-message", 0usize));
    std::thread::sleep(std::time::Duration::from_millis(900));
    bench.click(cx, "chat-insert");
    bench.click(cx, "report-chat");
    bench.until(cx, "the groups are read again", |b, cx| {
        b.has(cx, "chat-space") && b.label(cx, "chat-space") != "Đang tải…"
    });
    assert_eq!(bench.label(cx, "chat-space"), "Team báo cáo");
}

#[gpui_kit::test]
async fn pick_messages_from_a_group(cx: &mut TestAppContext) {
    let redmine = redmine();
    let google = Google::start(&[(today(), "Sửa feedback công nợ")]);
    let connected = machine(&redmine)
        .with_google(&google, true)
        .remembers_group("spaces/TEAM");
    let bench = connected.open(cx);
    bench.click(cx, "nav-report");
    bench.click(cx, "report-chat");
    bench.wait_for(cx, ("chat-message", 0usize));
    assert_eq!(
        bench.label(cx, "chat-space"),
        "Team báo cáo",
        "the group last used"
    );
    let week = |from: chrono::NaiveDate| {
        let start = from
            .and_hms_opt(0, 0, 0)
            .unwrap()
            .and_local_timezone(chrono::Local)
            .unwrap();
        start
            .with_timezone(&chrono::Utc)
            .format("createTime > \"%Y-%m-%dT%H:%M:%SZ\"")
            .to_string()
    };
    assert!(
        google.asked()[0].starts_with(&week(today() - Days::new(6))),
        "7 days by default"
    );

    bench.click(cx, "chat-range");
    bench.click(cx, "range-quick-3");
    let first = crate::test_support::day_of_month(1);
    bench.until(cx, "this month is asked for", |_, _| {
        google.asked().last().unwrap().starts_with(&week(first))
    });

    // Two clicks make a range of one's own; days out of reach of the first do nothing.
    bench.click(cx, "chat-range");
    for _ in 0..3 {
        bench.click(cx, "range-previous");
    }
    let far = (0..3).fold(first, |d, _| {
        d.checked_sub_months(chrono::Months::new(1)).unwrap()
    });
    bench.click(cx, range_day(far));
    for _ in 0..3 {
        bench.click(cx, "range-next");
    }
    let asked = google.asked().len();
    bench.click(cx, range_day(first));
    assert!(bench.label(cx, "range-hint").contains("tối đa 62 ngày"));
    assert_eq!(google.asked().len(), asked);
    for _ in 0..2 {
        bench.click(cx, "range-previous");
    }
    bench.click(
        cx,
        range_day(first.checked_sub_months(chrono::Months::new(2)).unwrap()),
    );
    assert!(!bench.has(cx, "range-hint"));
    bench.until(cx, "the range is asked for", |_, _| {
        google.asked().last().unwrap().starts_with(&week(far))
    });

    bench.until(cx, "the messages are in", |b, cx| {
        b.label(cx, "chat-reload") == "Tải lại"
    });
    let asked = google.asked().len();
    bench.click(cx, "chat-reload");
    bench.until(cx, "asked again", |_, _| google.asked().len() > asked);
    bench.click(cx, "chat-cancel");
    assert!(!bench.has(cx, "chat-space"));

    // Not connected: the way to Settings instead.
    let bench = machine(&redmine).with_google(&google, false).open(cx);
    bench.click(cx, "nav-report");
    bench.click(cx, "report-chat");
    bench.wait_for(cx, "chat-settings");
    assert!(!bench.has(cx, "chat-space"));
    bench.click(cx, "chat-settings");
    assert!(bench.has(cx, "page-settings") && !bench.has(cx, "chat-settings"));
}

fn range_day(date: chrono::NaiveDate) -> (&'static str, usize) {
    ("range-day", crate::test_support::day_id_of(date).1)
}
