//! Hours logged outside the app after a report was analysed.

use gpui_kit::TestAppContext;
use logtime_service::model::Batch;

use crate::report_ui_tests::{TASK, analysed, analysis, element, machine, redmine, row};
use crate::test_support::{Bench, day_id, day_of_month};

fn existing(bench: &Bench, cx: &mut TestAppContext, summary: &str) {
    bench.until(cx, "the hours are worked out again", |b, cx| {
        b.has(cx, "report-summary") && b.label(cx, "report-summary").contains(summary)
    });
}

#[gpui_kit::test]
async fn an_open_result_follows_redmine(cx: &mut TestAppContext) {
    let redmine = redmine();
    let ledger = redmine.ledger();
    let machine = machine(&redmine).with_agent(&analysis(Some(42)), 0);
    let bench = machine.open(cx);
    analysed(&bench, cx);
    assert!(bench.label(cx, "report-summary").contains("1 logtime, 8h"));

    // 5h by hand on Redmine's own page.
    bench.click(cx, "nav-calendar");
    ledger.log(day_of_month(1), 43, 5.0);
    bench.click(cx, "nav-report");
    existing(&bench, cx, "1 logtime, 3h");
    assert!(bench.label(cx, "report-rechecked").contains("tính lại"));

    // The same for a result kept from before the app was closed.
    ledger.log(day_of_month(1), 43, 1.0);
    let bench = machine.open(cx);
    bench.click(cx, "nav-report");
    existing(&bench, cx, "1 logtime, 2h");

    // Redmine cannot be asked: the figures say so, and can be asked for again.
    bench.click(cx, "nav-calendar");
    ledger.down(true);
    bench.click(cx, "nav-report");
    bench.wait_for(cx, "report-stale");
    ledger.down(false);
    ledger.log(day_of_month(1), 43, 1.0);
    bench.click_ready(cx, "report-recheck");
    existing(&bench, cx, "1 logtime, 1h");
    assert!(!bench.has(cx, "report-stale"));
}

#[gpui_kit::test]
async fn a_write_checks_redmine_first(cx: &mut TestAppContext) {
    let redmine = redmine();
    let ledger = redmine.ledger();
    let bench = machine(&redmine)
        .with_agent(&analysis(Some(42)), 0)
        .open(cx);
    analysed(&bench, cx);

    // Logged elsewhere while the result was on screen: nothing to confirm until it was seen.
    ledger.log(day_of_month(1), 43, 6.0);
    bench.click_ready(cx, "report-write");
    bench.wait_for(cx, "report-rechecked");
    assert!(!bench.has(cx, "write-confirm"));
    existing(&bench, cx, "1 logtime, 2h");

    // Without an answer there is no confirmation either.
    ledger.down(true);
    bench.click_ready(cx, "report-write");
    bench.wait_for(cx, "report-error");
    assert!(!bench.has(cx, "write-confirm"));
    ledger.down(false);

    // Hours the user typed are theirs, even above the day's.
    bench.click(cx, element("hours", &row(day_of_month(1))));
    bench.act(cx, gpui_kit::component::input::SelectAll);
    bench.type_text(cx, "3");
    bench.click_ready(cx, "report-write");
    bench.wait_for(cx, "write-confirm");
    bench.click(cx, "write-ack");
    bench.click_ready(cx, "write-confirm");
    bench.wait_for(cx, "write-close");
    let hours: Vec<_> = ledger
        .entries()
        .iter()
        .map(|e| e["hours"].as_f64())
        .collect();
    assert_eq!(hours, [Some(6.0), Some(3.0)]);
}

#[gpui_kit::test]
async fn the_report_of_a_day_follows_redmine_too(cx: &mut TestAppContext) {
    let redmine = redmine();
    let ledger = redmine.ledger();
    let day = day_of_month(1);
    let machine = machine(&redmine).with_agent(&analysis(Some(42)), 0);
    let open_day = |cx: &mut TestAppContext| {
        let bench = machine.open_sized(cx, 1280., 1200.);
        bench.wait_for(cx, day_id(1));
        bench.click(cx, day_id(1));
        bench.click(cx, "day-report");
        bench.wait_for(cx, "report-text");
        bench
    };
    let bench = open_day(cx);
    bench.click(cx, "report-text");
    bench.type_text(cx, TASK);
    bench.click(cx, "report-analyze");
    existing(&bench, cx, "1 logtime, 8h");

    bench.click(cx, "day-report-close");
    ledger.log(day, 43, 2.0);
    bench.click(cx, "day-report");
    existing(&bench, cx, "1 logtime, 6h");

    // Another write of this app, while the result is on screen.
    ledger.log(day, 43, 1.0);
    let batch = Batch {
        id: 1,
        created_at: String::new(),
        label: String::new(),
        redmine_url: String::new(),
        ops: Vec::new(),
    };
    cx.update(|cx| crate::model::written(batch, cx));
    existing(&bench, cx, "1 logtime, 5h");

    ledger.log(day, 43, 1.0);
    let bench = open_day(cx);
    existing(&bench, cx, "1 logtime, 4h");
}

#[gpui_kit::test]
async fn coming_back_does_not_stop_a_write_on_its_way(cx: &mut TestAppContext) {
    let redmine = redmine();
    redmine.ledger();
    let bench = machine(&redmine)
        .with_agent(&analysis(Some(42)), 0)
        .open(cx);
    analysed(&bench, cx);
    // In one turn, so that no answer comes in between.
    cx.update(|cx| {
        let report = cx.global::<crate::model::kept::Kept>().report.clone();
        report.update(cx, |report, cx| {
            report.prepare(cx);
            assert!(report.preparing);
            report.recheck(cx);
        });
    });
    bench.wait_for(cx, "write-confirm");
}
