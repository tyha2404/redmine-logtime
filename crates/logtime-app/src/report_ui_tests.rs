use chrono::NaiveDate;
use gpui_kit::TestAppContext;
use serde_json::{Value, json};

use crate::test_support::{Bench, Machine, Redmine, day_id, day_of_month};

pub(crate) const TASK: &str = "Sửa feedback công nợ";

pub(crate) fn redmine() -> Redmine {
    let redmine = Redmine::start();
    redmine.user();
    redmine.work();
    redmine
}

/// One task of one day, under parent `parent`.
pub(crate) fn analysis(parent: Option<u32>) -> Value {
    let day = day_of_month(1);
    json!({
        "period_from": day, "period_to": day, "leave": [], "questions": ["Task này của dự án nào?"],
        "tasks": [{"key": "t1", "text": TASK, "parent_issue_id": parent, "parent_confidence": 0.9,
                   "existing_subtask_id": null, "days": [{"date": day, "weight": 1.0}]}],
    })
}

pub(crate) fn machine(redmine: &Redmine) -> Machine {
    Machine::new()
        .configured_for(&redmine.url())
        .settings(json!({
            "workdays": [1, 2, 3, 4, 5, 6, 7], "default_activity_id": 9, "subtask_tracker_id": 2,
        }))
}

pub(crate) fn row(date: NaiveDate) -> String {
    format!("t1|{date}")
}

/// Opens the report page and types a report.
pub(crate) fn write_report(bench: &Bench, cx: &mut TestAppContext) {
    bench.click(cx, "nav-report");
    bench.wait_for(cx, "report-text");
    bench.click(cx, "report-text");
    bench.type_text(cx, TASK);
}

pub(crate) fn analysed(bench: &Bench, cx: &mut TestAppContext) {
    write_report(bench, cx);
    bench.click(cx, "report-analyze");
    bench.wait_for(cx, "report-summary");
}

#[gpui_kit::test]
async fn a_report_becomes_logtime(cx: &mut TestAppContext) {
    let redmine = redmine();
    let ledger = redmine.ledger();
    let bench = machine(&redmine)
        .with_agent(&analysis(Some(42)), 0)
        .open(cx);
    analysed(&bench, cx);
    assert!(bench.label(cx, "report-summary").contains("1 logtime, 8h"));
    assert!(bench.label(cx, "report-questions").contains("dự án nào"));

    bench.click_ready(cx, "report-write");
    bench.wait_for(cx, "write-confirm");
    bench.click(cx, "write-ack");
    bench.click_ready(cx, "write-confirm");
    bench.wait_for(cx, "write-close");
    bench.click(cx, "write-close");
    assert!(
        !bench.has(cx, "report-summary"),
        "all written: the result closes"
    );
    assert!(
        bench
            .label(cx, "report-written")
            .contains("Đã ghi 1 logtime")
    );

    assert_eq!(ledger.entries()[0]["hours"], 8.0);
    bench.click(cx, "nav-calendar");
    bench.until(cx, "the day is full", |b, cx| {
        b.has(cx, day_id(1)) && b.label(cx, day_id(1)) == "Ngày 1: 8h, Đủ giờ"
    });
}

#[gpui_kit::test]
async fn analysis_survives_leaving_the_page(cx: &mut TestAppContext) {
    let redmine = redmine();
    redmine.ledger();
    let bench = machine(&redmine)
        .with_agent(&analysis(Some(42)), 1)
        .open(cx);
    write_report(&bench, cx);
    bench.click(cx, "report-analyze");
    assert!(bench.has(cx, "report-running"), "progress is shown");
    let switched = std::time::Instant::now();
    bench.click(cx, "nav-calendar");
    assert!(
        switched.elapsed() < std::time::Duration::from_millis(200),
        "SC-005"
    );
    assert!(!bench.has(cx, "report-running"));
    bench.click(cx, "nav-report");
    assert!(bench.has(cx, "report-running"), "still running");
    bench.wait_for(cx, "report-summary");
}

#[gpui_kit::test]
async fn the_run_log_can_be_cancelled(cx: &mut TestAppContext) {
    let redmine = redmine();
    redmine.ledger();
    let bench = machine(&redmine)
        .with_agent(&analysis(Some(42)), 5)
        .open(cx);
    write_report(&bench, cx);
    bench.click(cx, "report-analyze");
    bench.wait_for(cx, "report-cancel");
    bench.until(cx, "a second has passed", |b, cx| {
        b.label(cx, "report-running") == "AI đang làm việc, 1s"
    });
    bench.click(cx, "report-cancel");
    bench.wait_for(cx, "report-error");
    assert!(!bench.has(cx, "report-running"));
    assert!(!bench.has(cx, "report-summary"));
}

#[gpui_kit::test]
async fn edit_the_result_by_day(cx: &mut TestAppContext) {
    let redmine = redmine();
    let ledger = redmine.ledger();
    let bench = machine(&redmine).with_agent(&analysis(None), 0).open(cx);
    analysed(&bench, cx);
    assert!(
        bench
            .label(cx, "report-blocker")
            .contains("chưa có task cha")
    );

    bench.click(cx, element("task", &row(day_of_month(1))));
    bench.click(cx, "parent");
    bench.type_text(cx, "#42");
    bench.wait_for(cx, "parent-pick-42");
    bench.click(cx, "parent-pick-42");
    assert!(!bench.has(cx, "report-blocker"));
    // An existing sub-task of that parent, instead of a new one.
    bench.click(cx, "sub");
    bench.wait_for(cx, "sub-pick-44");
    bench.click(cx, "sub-pick-44");
    assert!(!bench.has(cx, "sub-subject"));
    assert!(
        bench
            .label(cx, element("task", &row(day_of_month(1))))
            .contains("#44")
    );
    bench.click(cx, "editor-done");
    assert!(!bench.has(cx, "parent"));

    let id = row(day_of_month(1));
    bench.click(cx, gpui_kit::SharedString::from(format!("tick-{id}")));
    assert!(
        bench
            .label(cx, "report-blocker")
            .contains("Không có giờ nào")
    );
    bench.click(cx, gpui_kit::SharedString::from(format!("tick-{id}")));
    assert!(bench.label(cx, "report-summary").contains("8h"));
    assert_eq!(ledger.posts(), 0, "editing writes nothing");

    bench.click_ready(cx, "report-write");
    bench.wait_for(cx, "write-confirm");
    bench.click(cx, "write-confirm");
    bench.wait_for(cx, "write-close");
    assert_eq!(ledger.entries()[0]["issue"]["id"], 44);
}

pub(crate) fn element(prefix: &str, id: &str) -> gpui_kit::SharedString {
    format!("{prefix}-{id}").into()
}

#[gpui_kit::test]
async fn typed_hours_are_the_ones_written(cx: &mut TestAppContext) {
    let redmine = redmine();
    let ledger = redmine.ledger();
    let bench = machine(&redmine)
        .with_agent(&analysis(Some(42)), 0)
        .open(cx);
    analysed(&bench, cx);

    bench.click(cx, element("hours", &row(day_of_month(1))));
    bench.act(cx, gpui_kit::component::input::SelectAll);
    bench.type_text(cx, "6");
    assert!(bench.label(cx, "report-summary").contains("1 logtime, 6h"));

    bench.click_ready(cx, "report-write");
    bench.wait_for(cx, "write-confirm");
    bench.click(cx, "write-ack");
    bench.click_ready(cx, "write-confirm");
    bench.wait_for(cx, "write-close");
    assert_eq!(ledger.entries()[0]["hours"], 6.0);
}

#[gpui_kit::test]
async fn a_day_off_has_no_hours_box(cx: &mut TestAppContext) {
    let redmine = redmine();
    redmine.ledger();
    let mut with_leave = analysis(Some(42));
    with_leave["leave"] = json!([{"date": day_of_month(1), "hours": 4.0}]);
    let bench = machine(&redmine).with_agent(&with_leave, 0).open(cx);
    analysed(&bench, cx);

    assert!(
        bench.has(cx, element("hours", &row(day_of_month(1)))),
        "work can be changed"
    );
    let leave = format!("leave|{}", day_of_month(1));
    assert!(bench.has(cx, element("tick", &leave)));
    assert!(
        !bench.has(cx, element("hours", &leave)),
        "its hours come from the report"
    );
}

#[gpui_kit::test]
async fn one_task_editor_opens_at_a_time(cx: &mut TestAppContext) {
    let redmine = redmine();
    redmine.ledger();
    let (first, second) = (day_of_month(1), day_of_month(2));
    let mut two_days = analysis(Some(42));
    two_days["period_to"] = json!(second);
    two_days["tasks"][0]["days"] =
        json!([{"date": first, "weight": 1.0}, {"date": second, "weight": 1.0}]);
    let bench = machine(&redmine).with_agent(&two_days, 0).open(cx);
    analysed(&bench, cx);

    bench.click(cx, element("task", &row(first)));
    assert!(bench.has(cx, element("editor", &row(first))));
    assert!(!bench.has(cx, element("editor", &row(second))));
}

#[gpui_kit::test]
async fn discard_keeps_the_text(cx: &mut TestAppContext) {
    let redmine = redmine();
    redmine.ledger();
    let machine = machine(&redmine).with_agent(&analysis(Some(42)), 0);
    let bench = machine.open(cx);
    analysed(&bench, cx);
    bench.click(cx, "report-discard");
    assert!(!bench.has(cx, "report-summary"));
    assert_eq!(bench.label(cx, "report-text"), TASK);

    let again = machine.open(cx);
    again.click(cx, "nav-report");
    again.wait_for(cx, "report-text");
    assert_eq!(again.label(cx, "report-text"), TASK);
    assert!(!again.has(cx, "report-summary"));
}

#[gpui_kit::test]
async fn an_answer_does_not_disturb_the_letter_being_typed(cx: &mut TestAppContext) {
    let redmine = redmine();
    redmine.ledger();
    let bench = machine(&redmine).open(cx);
    write_report(&bench, cx);
    bench.compose(cx, "report-text", " ấ");
    // Something the page asked for arrives: the tasks to choose from, say.
    cx.update(|cx| {
        let report = cx.global::<crate::model::kept::Kept>().report.clone();
        report.update(cx, |_, cx| cx.notify());
    });
    bench.frame(cx);
    bench.commit(cx, "report-text", " ấy");
    bench.type_text(cx, " xong");
    let text = bench.label(cx, "report-text");
    assert_eq!(text, format!("{TASK} ấy xong"));
}

#[gpui_kit::test]
async fn input_survives_errors_and_composing(cx: &mut TestAppContext) {
    let redmine = redmine();
    let ledger = redmine.ledger();
    // No agent on this machine.
    let bench = machine(&redmine).open(cx);
    write_report(&bench, cx);
    let long = format!("\n{}", "Việc rất dài “lạ” 🧪 <b>&amp; ".repeat(2000));
    // Pasted, as long reports are.
    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(long));
    bench.act(cx, gpui_kit::component::input::Paste);
    bench.compose(cx, "report-text", "ấ");
    bench.press(cx, "enter");
    assert!(
        !bench.has(cx, "report-running"),
        "Enter only ends the letter"
    );

    bench.click(cx, "report-analyze");
    bench.wait_for(cx, "report-error");
    assert!(bench.label(cx, "report-error").contains("Cài"));
    let text = bench.label(cx, "report-text");
    let head: String = text.chars().take(80).collect();
    assert!(text.starts_with(TASK), "{head:?}");
    assert!(text.contains("🧪 <b>&amp;"), "{head:?}");
    assert!(text.chars().count() > 50_000, "nothing is cut");
    assert_eq!(ledger.posts(), 0);
}

#[gpui_kit::test]
async fn drafts_survive_navigation(cx: &mut TestAppContext) {
    let redmine = redmine();
    redmine.ledger();
    let bench = machine(&redmine)
        .with_agent(&analysis(Some(42)), 0)
        .open(cx);
    analysed(&bench, cx);
    let id = row(day_of_month(1));
    bench.retype(cx, element("hours", &id), "6");

    // A form of a day, left half filled.
    bench.click(cx, "nav-calendar");
    bench.wait_for(cx, day_id(1));
    bench.click(cx, day_id(1));
    bench.click(cx, "day-add");
    bench.retype(cx, "entry-hours", "2.5");
    bench.click(cx, day_id(2));
    assert!(!bench.has(cx, "entry-hours"));
    bench.click(cx, "nav-report");
    assert!(bench.label(cx, "report-summary").contains("6h"));
    assert_eq!(bench.label(cx, "report-text"), TASK);
    bench.click(cx, "nav-calendar");
    bench.wait_for(cx, day_id(1));
    bench.click(cx, day_id(1));
    assert_eq!(bench.label(cx, "entry-hours"), "2.5");

    // Another Redmine: none of it applies there.
    cx.update(|cx| {
        let service = crate::model::service(cx);
        let mut settings = service.settings();
        settings.redmine_url = "http://127.0.0.1:9/other".into();
        service.save_settings(settings).unwrap();
        crate::model::settings_saved(cx);
    });
    bench.click(cx, "nav-report");
    assert_eq!(bench.label(cx, "report-text"), "");
    assert!(!bench.has(cx, "report-summary"));
}
