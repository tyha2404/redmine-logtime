use std::time::Duration;

use gpui_kit::TestAppContext;

use crate::report_ui_tests::{analysed, analysis, machine, redmine};
use crate::test_support::{Bench, Ledger, Redmine};

/// An analysed report with its confirmation open.
fn confirming(redmine: &Redmine, cx: &mut TestAppContext) -> (Bench, Ledger) {
    let ledger = redmine.ledger();
    let bench = machine(redmine).with_agent(&analysis(Some(42)), 0).open(cx);
    analysed(&bench, cx);
    bench.click_ready(cx, "report-write");
    bench.wait_for(cx, "write-confirm");
    (bench, ledger)
}

#[gpui_kit::test]
async fn nothing_is_written_before_confirming(cx: &mut TestAppContext) {
    let redmine = redmine();
    let (bench, ledger) = confirming(&redmine, cx);
    // A new sub-task has to be ticked off first.
    bench.click(cx, "write-confirm");
    assert!(bench.has(cx, "write-confirm"), "still asking");
    bench.click(cx, "write-cancel");
    assert!(!bench.has(cx, "write-confirm"));
    assert!(bench.has(cx, "report-summary"), "the result is kept");
    assert_eq!(ledger.posts(), 0);
}

#[gpui_kit::test]
async fn a_double_click_writes_once(cx: &mut TestAppContext) {
    let redmine = redmine();
    let (bench, ledger) = confirming(&redmine, cx);
    ledger.slow(Duration::from_millis(500));
    bench.click(cx, "write-ack");
    bench.click_ready(cx, "write-confirm");
    assert!(!bench.has(cx, "write-confirm"), "gone while writing");
    assert!(!bench.has(cx, "write-close"), "no way out while writing");
    bench.wait_for(cx, "write-close");
    assert_eq!(ledger.posts(), 1);
}

#[gpui_kit::test]
async fn retry_from_the_dialog(cx: &mut TestAppContext) {
    let redmine = redmine();
    let (bench, ledger) = confirming(&redmine, cx);
    ledger.refuse(1);
    bench.click(cx, "write-ack");
    bench.click_ready(cx, "write-confirm");
    bench.wait_for(cx, "write-retry");
    assert!(bench.label(cx, "write-title").contains("1 mục lỗi"));
    assert!(ledger.entries().is_empty());

    bench.click_ready(cx, "write-retry");
    bench.until(cx, "the retry is done", |b, cx| {
        b.has(cx, "write-close") && !b.has(cx, "write-retry")
    });
    assert_eq!(ledger.entries().len(), 1);
    assert_eq!(ledger.posts(), 2, "refused once, then sent once");
}

#[gpui_kit::test]
async fn quitting_asks_while_writing(cx: &mut TestAppContext) {
    let redmine = redmine();
    let (bench, ledger) = confirming(&redmine, cx);
    ledger.slow(Duration::from_millis(1500));
    bench.click(cx, "write-ack");
    bench.click_ready(cx, "write-confirm");

    bench.act(cx, crate::Quit);
    assert!(bench.has(cx, "quit-stay"), "Cmd+Q and the menu ask");
    bench.click(cx, "quit-stay");
    assert!(!bench.has(cx, "quit-stay"));

    assert!(!bench.close(cx), "the close button does not close");
    assert!(bench.has(cx, "quit-stay"));
    bench.click(cx, "quit-stay");

    bench.wait_for(cx, "write-close");
    assert!(bench.close(cx), "nothing to lose any more");
}

#[gpui_kit::test]
async fn a_written_report_cannot_be_written_again(cx: &mut TestAppContext) {
    let redmine = redmine();
    let ledger = redmine.ledger();
    let machine = machine(&redmine).with_agent(&analysis(Some(42)), 0);
    let bench = machine.open(cx);
    analysed(&bench, cx);
    bench.click_ready(cx, "report-write");
    bench.wait_for(cx, "write-confirm");
    bench.click(cx, "write-ack");
    bench.click_ready(cx, "write-confirm");
    bench.wait_for(cx, "write-close");

    // The app is quit with the result still on screen.
    let again = machine.open(cx);
    again.click(cx, "nav-report");
    again.wait_for(cx, "report-text");
    assert!(!again.has(cx, "report-summary"), "nothing left to write");
    assert_eq!(ledger.posts(), 1);
}

#[gpui_kit::test]
async fn preview_and_no_escape_while_writing(cx: &mut TestAppContext) {
    let redmine = redmine();
    let (bench, ledger) = confirming(&redmine, cx);
    bench.click(cx, "write-preview");
    bench.wait_for(cx, "write-requests");
    let requests = bench.label(cx, "write-requests");
    assert!(
        requests.contains("POST /issues.json") && requests.contains("POST /time_entries.json"),
        "{requests}"
    );
    assert!(requests.contains("\"hours\": 8.0"), "{requests}");
    assert_eq!(ledger.posts(), 0, "only a preview");
    bench.click(cx, "write-preview");
    assert!(!bench.has(cx, "write-requests"));

    ledger.slow(Duration::from_millis(800));
    bench.click(cx, "write-ack");
    bench.click_ready(cx, "write-confirm");
    bench.press(cx, "escape");
    assert!(bench.has(cx, "write-title"), "still there while writing");
    bench.wait_for(cx, "write-history");
    bench.click(cx, "write-history");
    assert!(bench.has(cx, "page-history") && !bench.has(cx, "write-title"));

    // Before writing, Esc is a no.
    let redmine = crate::report_ui_tests::redmine();
    let (bench, ledger) = confirming(&redmine, cx);
    bench.press(cx, "escape");
    assert!(!bench.has(cx, "write-confirm"));
    assert_eq!(ledger.posts(), 0);
}

#[gpui_kit::test]
async fn it_counts_as_writing_from_the_click_on(cx: &mut TestAppContext) {
    let redmine = redmine();
    let (bench, _ledger) = confirming(&redmine, cx);
    bench.click(cx, "write-ack");
    // Before the request had any time to start.
    let why = bench.right_after(cx, "write-confirm", crate::leaving::why_no_restart);
    assert!(why.is_some_and(|why| why.contains("Đang ghi")), "{why:?}");
    bench.wait_for(cx, "write-close");
    let why = cx.update(|cx| crate::leaving::why_no_restart(cx));
    assert_eq!(why, None, "and no longer than the answer");
}
