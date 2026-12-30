use gpui_kit::TestAppContext;

use crate::report_ui_tests::{machine, redmine};
use crate::test_support::{Machine, Redmine, day_id};

#[gpui_kit::test]
async fn a_damaged_file_is_reported(cx: &mut TestAppContext) {
    // Settings nobody can read: the app says so and leaves them alone.
    let machine = Machine::new();
    let settings = machine.paths().settings_file();
    std::fs::create_dir_all(machine.paths().config).unwrap();
    std::fs::write(&settings, "{broken").unwrap();
    let bench = machine.open(cx);
    bench.wait_for(cx, "data-warning");
    assert!(
        bench.label(cx, "data-warning").contains("cài đặt"),
        "{}",
        bench.label(cx, "data-warning")
    );
    assert_eq!(std::fs::read_to_string(&settings).unwrap(), "{broken");

    // A history that is not a database.
    let redmine = Redmine::start();
    redmine.user();
    redmine.entries(&[]);
    let machine = Machine::new().configured_for(&redmine.url());
    let history = machine.paths().database_file();
    std::fs::create_dir_all(machine.paths().data).unwrap();
    let garbage = "not a database, but long enough to look like a file of one".repeat(8);
    std::fs::write(&history, &garbage).unwrap();
    let bench = machine.open(cx);
    bench.wait_for(cx, "data-warning");
    assert!(
        bench.label(cx, "data-warning").contains("lịch sử"),
        "{}",
        bench.label(cx, "data-warning")
    );
    assert_eq!(std::fs::read_to_string(&history).unwrap(), garbage);
}
#[gpui_kit::test]
async fn empty_places_say_what_to_do(cx: &mut TestAppContext) {
    let redmine = redmine();
    redmine.ledger();
    let bench = machine(&redmine).open(cx);
    bench.wait_for(cx, "month-empty");
    assert!(bench.label(cx, "month-empty").contains("nhập báo cáo"));
    bench.click(cx, day_id(1));
    let day = bench.label(cx, "day-empty");
    assert!(
        day.contains("Chưa có logtime") && day.contains("Nhập báo cáo"),
        "{day}"
    );

    bench.click(cx, "nav-history");
    bench.wait_for(cx, "history-empty");
    let history = bench.label(cx, "history-empty");
    assert!(
        history.contains("Chưa ghi lần nào") && history.contains("Ghi logtime"),
        "{history}"
    );
    bench.click(cx, "history-start");
    assert!(bench.has(cx, "page-report"));
}
