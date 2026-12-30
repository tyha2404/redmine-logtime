//! The one change made to work already on Redmine: the name of its task.

use gpui_kit::TestAppContext;
use serde_json::json;

use crate::report_ui_tests::{element, machine};
use crate::test_support::{Redmine, day_id, day_of_month};

#[gpui_kit::test]
async fn only_the_name_can_change(cx: &mut TestAppContext) {
    let redmine = Redmine::start();
    redmine.user();
    let issues = redmine.work();
    let day = day_of_month(1);
    let ledger = redmine.logged(&[(day, 44, 8.0, "Việc cũ")]);
    let bench = machine(&redmine).open(cx);
    bench.wait_for(cx, day_id(1));
    bench.click(cx, day_id(1));
    bench.click(cx, element("rename", "600"));
    assert_eq!(bench.label(cx, "rename-subject"), "Sửa giao diện công nợ");

    bench.click(cx, "rename-save");
    assert_eq!(bench.label(cx, "rename-error"), "Tên chưa thay đổi.");
    bench.retype(cx, "rename-subject", " ");
    bench.press(cx, "enter");
    assert_eq!(bench.label(cx, "rename-error"), "Nhập tên task.");
    bench.retype(cx, "rename-subject", "Sửa giao diện báo cáo");
    bench.press(cx, "enter");
    bench.wait_for(cx, "write-confirm");
    assert_eq!(bench.label(cx, "write-title"), "Đổi tên task trên Redmine?");
    assert_eq!(issues.subject(44), "Sửa giao diện công nợ", "asked first");
    bench.click_ready(cx, "write-confirm");
    bench.wait_for(cx, "write-close");
    bench.click(cx, "write-close");
    assert_eq!(issues.subject(44), "Sửa giao diện báo cáo");
    let entry = &ledger.entries()[0];
    assert_eq!(
        (entry["hours"].clone(), entry["comments"].clone()),
        (json!(8.0), json!("Việc cũ"))
    );
    assert_eq!(ledger.posts(), 0);
    bench.until(cx, "the day shows the new name", |b, cx| {
        b.has(cx, ("entry", 600usize))
            && b.label(cx, ("entry", 600usize))
                .contains("Sửa giao diện báo cáo")
    });
    // Nothing else can be done to it.
    for gone in ["entry-edit-600", "entry-delete-600", "undo-600"] {
        assert!(!bench.has(cx, gone));
    }
    bench.click(cx, "nav-history");
    bench.wait_for(cx, "history-op-0");
    let said = bench.label(cx, "history-op-0");
    assert!(said.contains("Đổi tên #44"), "{said}");
    assert!(!bench.has(cx, "history-undo"));

    // Leave keeps the name HR reads.
    let leave = json!([{"key": "annual", "label": "Nghỉ phép năm", "project_id": 1, "activity_id": 11,
                        "verb": "xin nghỉ phép"}]);
    let bench = machine(&redmine)
        .settings(json!({ "leave_types": leave }))
        .open(cx);
    bench.wait_for(cx, day_id(1));
    bench.click(cx, day_id(1));
    assert!(bench.has(cx, ("entry", 600usize)));
    assert!(!bench.has(cx, element("rename", "600")));
}
