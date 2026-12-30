//! Logging by hand from the day panel.

use gpui_kit::TestAppContext;
use serde_json::json;

use crate::report_ui_tests::{machine, redmine};
use crate::test_support::{Bench, day_id, day_of_month};

fn open_form(bench: &Bench, cx: &mut TestAppContext) {
    bench.wait_for(cx, day_id(1));
    bench.click(cx, day_id(1));
    bench.click(cx, "day-add");
    bench.wait_for(cx, "entry-submit");
}

fn pick_parent(bench: &Bench, cx: &mut TestAppContext) {
    bench.click(cx, "entry-issue");
    bench.type_text(cx, "cong no");
    bench.wait_for(cx, "entry-issue-pick-42");
    bench.click(cx, "entry-issue-pick-42");
}

#[gpui_kit::test]
async fn log_by_hand(cx: &mut TestAppContext) {
    let redmine = redmine_with_field();
    let (redmine, issues) = redmine;
    let ledger = redmine.ledger();
    let bench = machine(&redmine).open_sized(cx, 1280., 1200.);
    open_form(&bench, cx);
    pick_parent(&bench, cx);
    bench.retype(cx, "entry-hours", "1,5");
    bench.click(cx, "entry-comments");
    bench.type_text(cx, "Họp");
    // Enter while a letter is being composed only ends the letter.
    bench.compose(cx, "entry-comments", "ấ");
    bench.press(cx, "enter");
    assert!(!bench.has(cx, "write-confirm"));
    bench.commit(cx, "entry-comments", "ấm");
    bench.press(cx, "enter");
    bench.wait_for(cx, "write-confirm");
    assert_eq!(ledger.posts(), 0, "nothing before the confirmation");
    bench.click(cx, "write-confirm");
    bench.wait_for(cx, "write-close");
    bench.click(cx, "write-close");
    let entry = &ledger.entries()[0];
    assert_eq!(
        (entry["issue"]["id"].clone(), entry["hours"].clone()),
        (json!(42), json!(1.5))
    );
    bench.until(cx, "the day shows it", |b, cx| {
        b.label(cx, day_id(1)).starts_with("Ngày 1: 1.5h")
    });
    assert!(!bench.has(cx, "entry-submit"), "the form is done with");

    // A new sub-task, refused for a field that has to be filled in.
    open_form(&bench, cx);
    bench.click(cx, "entry-subtask");
    pick_parent(&bench, cx);
    bench.click(cx, "entry-subject");
    bench.type_text(cx, "Viết tài liệu");
    bench.click(cx, "entry-submit");
    bench.wait_for(cx, "write-confirm");
    bench.click(cx, "write-ack");
    bench.click_ready(cx, "write-confirm");
    bench.wait_for(cx, "write-retry");
    assert!(issues.created().is_empty());
    bench.wait_for(cx, "field-4");
    assert_eq!(bench.label(cx, "field-4"), "Backend", "as its sibling has");
    bench.click_ready(cx, "write-retry");
    bench.until(cx, "written", |b, cx| {
        b.has(cx, "write-close") && !b.has(cx, "write-retry")
    });
    assert_eq!(issues.created()[0]["custom_fields"][0]["value"], "Backend");
    assert_eq!(ledger.entries().len(), 2);
}

fn redmine_with_field() -> (crate::test_support::Redmine, crate::test_support::Issues) {
    let redmine = crate::test_support::Redmine::start();
    redmine.user();
    let issues = redmine.work();
    issues.need_a_field();
    (redmine, issues)
}

#[gpui_kit::test]
async fn the_entry_form_says_what_is_wrong(cx: &mut TestAppContext) {
    let redmine = redmine();
    redmine.logged(&[(day_of_month(1), 44, 3.0, "")]);
    let leave = json!([{"key": "annual", "label": "Nghỉ phép năm", "project_id": 108, "activity_id": 11,
                        "verb": "xin nghỉ phép"}]);
    let bench = machine(&redmine)
        .settings(json!({"leave_types": leave, "default_activity_id": null}))
        .open_sized(cx, 1280., 1200.);
    open_form(&bench, cx);
    assert_eq!(bench.label(cx, "entry-hours"), "5", "what the day has left");
    let submit = |bench: &Bench, cx: &mut TestAppContext| {
        bench.click(cx, "entry-submit");
        bench.label(cx, "entry-error")
    };
    assert_eq!(submit(&bench, cx), "Chọn issue để ghi vào.");
    pick_parent(&bench, cx);
    assert!(
        !bench.has(cx, "entry-error"),
        "an old complaint goes on a change"
    );
    bench.retype(cx, "entry-hours", "25");
    assert!(submit(&bench, cx).contains("không quá 24"));
    bench.retype(cx, "entry-hours", "2");
    assert_eq!(submit(&bench, cx), "Chọn hoạt động.");
    bench.click(cx, "entry-activity");
    // Development and Meeting; the leave activity is not offered.
    assert!(bench.has(cx, "entry-activity-1") && !bench.has(cx, "entry-activity-2"));
    bench.click(cx, "entry-activity-0");
    bench.click(cx, "entry-subtask");
    assert_eq!(submit(&bench, cx), "Nhập tên task con.");
    bench.click(cx, "entry-cancel");
    assert!(!bench.has(cx, "entry-submit"));
    open_form(&bench, cx);
    assert_eq!(
        bench.label(cx, "entry-hours"),
        "5",
        "cancelled: nothing is kept"
    );
}
