use gpui_kit::TestAppContext;
use serde_json::json;

use crate::test_support::{Bench, KEY, Machine, Redmine, day_id};

#[gpui_kit::test]
async fn connect_then_see_the_month(cx: &mut TestAppContext) {
    let redmine = Redmine::start();
    redmine.user();
    redmine.entries(&[(1, 42, 8.0), (2, 42, 3.0)]);
    redmine.issues(&[
        (42, "Sửa feedback công nợ", Some(10)),
        (10, "Quản lý công nợ", None),
    ]);

    let machine = Machine::new();
    let bench = machine.open(cx);
    bench.wait_for(cx, "setup-url");
    bench.click(cx, "setup-url");
    bench.type_text(cx, &redmine.url());
    bench.click(cx, "setup-key");
    bench.type_text(cx, KEY);
    bench.click(cx, "setup-connect");

    bench.wait_for(cx, "setup-done");
    assert!(
        bench.label(cx, "setup-done").contains("Dev A"),
        "it says who signed in"
    );

    let first = day_id(1);
    bench.wait_for(cx, first);
    assert!(
        bench.label(cx, first).starts_with("Ngày 1: 8h"),
        "{}",
        bench.label(cx, first)
    );
    assert_eq!(machine.saved_key().as_deref(), Some(KEY));

    let second = ("day", first.1 + 1);
    bench.click(cx, second);
    bench.wait_for(cx, ("entry", 901usize));
    let entry = bench.label(cx, ("entry", 901usize));
    for part in ["Dự án thử", "Quản lý công nợ", "Sửa feedback công nợ", "3h"] {
        assert!(entry.contains(part), "{entry}");
    }
}

fn connect_with(bench: &Bench, cx: &mut TestAppContext, url: &str) {
    bench.wait_for(cx, "setup-url");
    bench.click(cx, "setup-url");
    bench.type_text(cx, url);
    bench.click(cx, "setup-key");
    bench.type_text(cx, KEY);
    bench.click(cx, "setup-connect");
}

#[gpui_kit::test]
async fn a_failed_connection_keeps_the_fields(cx: &mut TestAppContext) {
    let redmine = Redmine::start();
    redmine.answer_once("/users/current.json", 401, json!({}));
    redmine.user();
    redmine.entries(&[]);

    let machine = Machine::new();
    let bench = machine.open(cx);
    connect_with(&bench, cx, &redmine.url());

    bench.wait_for(cx, "setup-error");
    assert!(
        bench.label(cx, "setup-error").contains("API key"),
        "{}",
        bench.label(cx, "setup-error")
    );
    assert_eq!(machine.saved_key(), None, "a refused key is not saved");
    assert_eq!(
        bench.find(cx, "setup-url-input").unwrap().value(),
        Some(redmine.url().as_str())
    );

    // The same fields, tried again.
    bench.click(cx, "setup-connect");
    bench.wait_for(cx, "nav-calendar");
    assert_eq!(machine.saved_key().as_deref(), Some(KEY));
}

#[gpui_kit::test]
async fn an_old_install_opens_on_the_calendar(cx: &mut TestAppContext) {
    let redmine = Redmine::start();
    redmine.user();
    redmine.entries(&[(1, 42, 8.0)]);
    redmine.issues(&[(42, "Sửa feedback công nợ", None)]);

    let bench = Machine::new().configured_for(&redmine.url()).open(cx);

    bench.wait_for(cx, "nav-calendar");
    assert!(
        !bench.has(cx, "setup-connect"),
        "no address or key is asked again"
    );
    bench.wait_for(cx, day_id(1));
}

#[gpui_kit::test]
async fn setup_checks_its_fields(cx: &mut TestAppContext) {
    let machine = Machine::new();
    let bench = machine.open(cx);
    bench.wait_for(cx, "setup-connect");

    bench.click(cx, "setup-connect");
    bench.wait_for(cx, "setup-error");
    assert_eq!(
        bench.label(cx, "setup-error"),
        "Nhập địa chỉ Redmine, ví dụ https://redmine.congty.vn"
    );

    // The cursor is already in the field that is missing.
    bench.type_text(cx, "redmine.example.invalid/");
    bench.click(cx, "setup-connect");
    assert_eq!(bench.label(cx, "setup-error"), "Nhập API key của bạn.");

    bench.type_text(cx, KEY);
    bench.click(cx, "setup-connect");
    bench.until(cx, "the address is completed", |b, cx| {
        b.find(cx, "setup-url-input").unwrap().value() == Some("https://redmine.example.invalid")
    });

    // The buttons are locked until the attempt ends.
    bench.wait_for(cx, "setup-error");

    bench.click(cx, "setup-open-settings");
    bench.wait_for(cx, "page-settings");
    assert!(bench.has(cx, "nav-settings"));
    assert_eq!(machine.saved_key(), None);
}

#[gpui_kit::test]
async fn a_new_machine_starts_at_setup(cx: &mut TestAppContext) {
    let bench = Machine::new().open(cx);
    bench.wait_for(cx, "setup-connect");
    assert!(bench.has(cx, "setup-url"));
    assert!(bench.has(cx, "setup-key"));
    // Nothing else is usable yet.
    for hidden in [
        "nav-calendar",
        "nav-report",
        "nav-leave",
        "nav-history",
        "nav-settings",
    ] {
        assert!(!bench.has(cx, hidden), "{hidden}");
    }
}
