//! Settings: four groups, one save, nothing lost by leaving.

use std::time::Duration;

use chrono::Datelike as _;
use gpui_kit::{TestAppContext, px};
use logtime_core::{AiAgent, Settings};
use serde_json::{Value, json};

use crate::report_ui_tests::{TASK, element, machine, redmine, write_report};
use crate::test_support::{Bench, Google, Machine, Redmine, day_of_month};

const ACCOUNT: &str = "settings-tab-account";
const WORK: &str = "settings-tab-work";
const AI: &str = "settings-tab-ai";
const APP: &str = "settings-tab-app";

fn saved(machine: &Machine) -> Settings {
    machine.service().settings()
}

/// Tall enough to press everything on a page without scrolling.
fn open(machine: &Machine, cx: &mut TestAppContext) -> Bench {
    machine.open_sized(cx, 1280., 2600.)
}

/// Settings on `tab`, with the lists from Redmine read.
fn open_tab(bench: &Bench, cx: &mut TestAppContext, tab: &'static str) {
    bench.click(cx, "nav-settings");
    bench.until(cx, "the lists are read", |b, cx| {
        !b.has(cx, "settings-lists-loading")
    });
    bench.click(cx, tab);
}

fn save(bench: &Bench, cx: &mut TestAppContext) {
    bench.click_ready(cx, "settings-save");
    bench.wait_for(cx, "settings-saved");
}

fn ready() -> (Redmine, Machine) {
    let redmine = redmine();
    redmine.ledger();
    let machine = machine(&redmine);
    (redmine, machine)
}

fn reply(text: &str) -> Value {
    json!({ "reply": text })
}

#[gpui_kit::test]
async fn settings_round_trip(cx: &mut TestAppContext) {
    let (_redmine, machine) = ready();
    let bench = open(&machine, cx);
    open_tab(&bench, cx, WORK);
    assert!(!bench.has(cx, "settings-save"), "nothing to save yet");
    bench.retype(cx, "settings-hours", "7.5");
    bench.click(cx, "settings-weekday-7");
    bench.retype(cx, "settings-holidays", "02/09/2026");
    bench.click(cx, AI);
    bench.click(cx, "settings-activity");
    bench.click(cx, "settings-activity-2");
    bench.click(cx, "settings-tracker");
    bench.click(cx, "settings-tracker-2");
    bench.click(cx, APP);
    bench.retype(cx, "settings-reminder-time", "16:45");
    bench.click(cx, "settings-start-at-login");
    save(&bench, cx);
    assert!(!bench.has(cx, "settings-save"));

    let now = saved(&machine);
    assert_eq!((now.hours_per_day, now.workdays.len()), (7.5, 6));
    assert_eq!(now.holidays[0].to_string(), "2026-09-02");
    assert_eq!(now.default_activity_id, Some(10));
    assert_eq!(now.subtask_tracker_id, Some(3));
    assert_eq!(now.reminder_time, "16:45");
    assert!(now.start_at_login && now.reminder_enabled);

    // The app is closed and opened again.
    let bench = open(&machine, cx);
    open_tab(&bench, cx, WORK);
    assert_eq!(bench.label(cx, "settings-hours"), "7.5");
    assert_eq!(bench.label(cx, "settings-holidays"), "2026-09-02");
    bench.click(cx, AI);
    assert_eq!(bench.label(cx, "settings-activity"), "Meeting");
    assert_eq!(bench.label(cx, "settings-tracker"), "Bug");
    bench.click(cx, APP);
    assert_eq!(bench.label(cx, "settings-reminder-time"), "16:45");
    assert!(!bench.has(cx, "settings-save"), "as saved");
}

#[gpui_kit::test]
async fn leaving_unsaved_settings_asks(cx: &mut TestAppContext) {
    let (_redmine, machine) = ready();
    let bench = open(&machine, cx);
    open_tab(&bench, cx, WORK);
    bench.click(cx, "nav-report");
    bench.click(cx, "nav-settings");
    assert!(
        !bench.has(cx, "unsaved-stay"),
        "nothing changed, nothing asked"
    );

    bench.retype(cx, "settings-hours", "6");
    bench.click(cx, "nav-calendar");
    assert!(bench.has(cx, "unsaved-discard") && bench.has(cx, "unsaved-save"));
    bench.press(cx, "escape");
    assert!(!bench.has(cx, "unsaved-stay"), "Esc stays");
    assert!(bench.has(cx, "page-settings"));
    assert_eq!(bench.label(cx, "settings-hours"), "6");
    assert!(!bench.close(cx), "closing the window asks too");
    bench.click(cx, "quit-stay");

    // A wrong value cannot be saved: stay where it is.
    bench.retype(cx, "settings-hours", "0");
    bench.click(cx, AI);
    bench.click(cx, "nav-calendar");
    bench.click(cx, "unsaved-save");
    bench.wait_for(cx, "settings-error");
    assert!(
        bench.has(cx, "settings-hours"),
        "the group with the mistake opens"
    );
    assert!(bench.label(cx, "settings-error").contains("quá 24"));

    bench.retype(cx, "settings-hours", "7");
    assert!(
        !bench.has(cx, "settings-error"),
        "editing retires the message"
    );
    bench.click(cx, "nav-calendar");
    bench.click(cx, "unsaved-save");
    bench.wait_for(cx, "page-calendar");
    assert_eq!(saved(&machine).hours_per_day, 7.0);

    bench.click(cx, "nav-settings");
    bench.retype(cx, "settings-hours", "5");
    bench.click(cx, "nav-calendar");
    bench.click(cx, "unsaved-discard");
    bench.wait_for(cx, "page-calendar");
    assert!(bench.close(cx), "nothing is unsaved any more");
    bench.click(cx, "nav-settings");
    assert_eq!(bench.label(cx, "settings-hours"), "7");
    assert_eq!(saved(&machine).hours_per_day, 7.0);
}

#[gpui_kit::test]
async fn declare_recurring_work(cx: &mut TestAppContext) {
    let (_redmine, machine) = ready();
    let machine = machine.remembers(&[TASK]);
    let bench = open(&machine, cx);
    open_tab(&bench, cx, AI);
    assert!(bench.has(cx, "recurring-none"));
    bench.click(cx, "recurring-add");
    bench.click_ready(cx, "settings-save");
    bench.wait_for(cx, "settings-error");
    let said = bench.label(cx, "settings-error");
    assert!(said.contains("Chọn issue"), "{said}");

    bench.click(cx, "recurring-0-issue");
    bench.click(cx, "recurring-0-issue-input");
    bench.type_text(cx, "42");
    bench.wait_for(cx, "recurring-0-issue-pick-42");
    bench.click(cx, "recurring-0-issue-pick-42");
    bench.retype(cx, "recurring-0-hours", "5");
    let said = bench.label(cx, "recurring-heavy");
    assert!(said.contains("5h trên 8h"), "{said}");
    let weekday = day_of_month(1).weekday().number_from_monday();
    let day = format!("recurring-0-day-{weekday}");
    bench.click(cx, element("recurring-0-day", &weekday.to_string()));
    assert!(!bench.has(cx, "recurring-heavy"), "{day}: once a week only");
    bench.retype(cx, "recurring-0-hours", "0.5");
    bench.retype(cx, "recurring-0-comments", "Họp daily");
    save(&bench, cx);
    let task = saved(&machine).recurring.remove(0);
    assert_eq!((task.issue_id, task.hours), (42, 0.5));
    assert_eq!(task.weekdays, [weekday as u8]);
    assert_eq!(task.comments, "Họp daily");

    // A quick match proposes it on its day.
    let row = element("tick", &format!("rec|{}|{}", task.id, day_of_month(1)));
    write_report(&bench, cx);
    bench.retype(
        cx,
        "report-text",
        &format!("{}\n{TASK}", day_of_month(1).format("%d/%m")),
    );
    bench.click(cx, "report-quick");
    bench.wait_for(cx, row.clone());

    bench.click(cx, "nav-settings");
    bench.click(cx, "recurring-0-paused");
    save(&bench, cx);
    assert!(saved(&machine).recurring[0].paused);
    bench.click(cx, "recurring-0-remove");
    save(&bench, cx);
    assert!(saved(&machine).recurring.is_empty());
}

#[gpui_kit::test]
async fn each_save_is_confirmed_for_its_full_time(cx: &mut TestAppContext) {
    let (_redmine, machine) = ready();
    let bench = open(&machine, cx);
    open_tab(&bench, cx, "settings-tab-app");
    bench.click(cx, "settings-start-at-login");
    save(&bench, cx);
    cx.executor().advance_clock(Duration::from_millis(600));
    bench.click(cx, "settings-start-at-login");
    save(&bench, cx);
    // The first message would have gone by now.
    cx.executor().advance_clock(Duration::from_millis(900));
    bench.frame(cx);
    assert!(bench.has(cx, "settings-saved"));
    cx.executor().advance_clock(Duration::from_millis(2000));
    bench.frame(cx);
    assert!(!bench.has(cx, "settings-saved"));
}

#[gpui_kit::test]
async fn ai_and_chat_settings(cx: &mut TestAppContext) {
    let (_redmine, machine) = ready();
    let google = Google::start(&[]);
    let machine = machine
        .with_google(&google, false)
        .with_agent(&reply("Sẵn sàng."), 0);
    let bench = open(&machine, cx);
    open_tab(&bench, cx, AI);
    bench.click_ready(cx, "settings-ai-test");
    bench.wait_for(cx, "settings-ai-result");
    let said = bench.label(cx, "settings-ai-result");
    assert_eq!(said, "Claude trả lời: “Sẵn sàng.”");

    // Another agent, not installed here: what to do is said.
    bench.click(cx, "settings-agent-2");
    assert!(
        !bench.has(cx, "settings-ai-result"),
        "about the other agent"
    );
    save(&bench, cx);
    assert_eq!(saved(&machine).ai_agent, AiAgent::Opencode);
    bench.click_ready(cx, "settings-ai-test");
    bench.wait_for(cx, "settings-ai-result");
    let said = bench.label(cx, "settings-ai-result");
    assert!(said.contains("opencode") && said.contains("Cài"), "{said}");
    bench.click(cx, "settings-agent-0");
    save(&bench, cx);

    // The structure of Redmine, and the user's notes beside it.
    assert!(bench.has(cx, "profile-none"));
    let machine = machine.with_agent(
        &json!({"parent_rule": {"tracker_names": ["Epic"], "role_names": ["BA"], "description": "Epic do BA tạo"},
                "subtask_tracker_id": 2, "projects": [], "naming": "", "summary": "Có hai cấp"}),
        1,
    );
    bench.click_ready(cx, "profile-run");
    bench.wait_for(cx, "profile-running");
    bench.wait_for(cx, "profile-rule");
    assert!(bench.label(cx, "profile-rule").contains("Epic do BA tạo"));
    bench.click(cx, "profile-notes");
    bench.type_text(cx, "Dự án ABC có tiền tố");
    bench.click_ready(cx, "profile-save-notes");
    bench.wait_for(cx, "profile-said");
    let profile = machine.service().profile().unwrap().unwrap();
    assert_eq!(profile.user_notes, "Dự án ABC có tiền tố");
    assert_eq!(profile.parent_rule.description, "Epic do BA tạo");

    // Google: stop waiting for the browser, then agree in it.
    bench.click(cx, ACCOUNT);
    let connect = bench.find(cx, "google-connect").unwrap();
    assert_eq!(connect.disabled(), Some(true), "both boxes are needed");
    bench.click(cx, "google-client-id");
    bench.type_text(cx, "123.apps.googleusercontent.com");
    bench.click(cx, "google-secret");
    bench.type_text(cx, "secret");
    bench.click(cx, "google-connect");
    bench.wait_for(cx, "google-waiting");
    bench.until(cx, "the browser opens", |_, _| !machine.opened().is_empty());
    let page = machine.opened().pop().unwrap();
    assert!(
        page.contains("readonly") && !page.contains("secret"),
        "{page}"
    );
    bench.click(cx, "google-cancel");
    bench.wait_for(cx, "google-notice");
    machine.browser_agrees(true);
    bench.click_ready(cx, "google-connect");
    bench.wait_for(cx, "google-connected");
    assert!(
        bench
            .label(cx, "google-connected")
            .contains("dev@congty.vn")
    );
    bench.click(cx, "google-disconnect");
    bench.wait_for(cx, "google-connect");
    assert!(!machine.service().gchat_status().connected);
}

#[gpui_kit::test]
async fn housekeeping_actions(cx: &mut TestAppContext) {
    let (redmine, machine) = ready();
    let machine = machine.remembers(&["Việc a", "Việc b"]);
    let bench = open(&machine, cx);
    open_tab(&bench, cx, APP);
    bench.click(cx, "settings-open-logs");
    let logs = machine.paths().logs;
    assert_eq!(machine.opened(), [logs.to_string_lossy()]);

    bench.click(cx, AI);
    assert!(bench.label(cx, "memory-count").contains("2 việc"));
    bench.click(cx, "memory-forget");
    assert_eq!(machine.service().memory_count().unwrap(), 2, "asked first");
    bench.click(cx, "memory-confirm");
    assert!(!bench.label(cx, "memory-count").contains("2 việc"));
    assert_eq!(machine.service().memory_count().unwrap(), 0);

    bench.click(cx, ACCOUNT);
    bench.click(cx, "settings-test");
    bench.wait_for(cx, "settings-connection");
    let said = bench.label(cx, "settings-connection");
    assert!(said.contains("Dev A (dev1)"), "{said}");
    let asked = redmine.asked("/users/current.json");
    bench.click(cx, "settings-forget-key");
    bench.click(cx, "settings-forget-key-confirm");
    bench.until(cx, "the key is gone", |_, _| machine.saved_key().is_none());
    bench.until(cx, "it is said", |b, cx| {
        b.label(cx, "settings-connection")
            .contains("Đã xoá API key")
    });
    assert!(!bench.has(cx, "settings-forget-key"));
    assert_eq!(redmine.asked("/users/current.json"), asked);
}

#[gpui_kit::test]
async fn settings_load_and_fail(cx: &mut TestAppContext) {
    let redmine = Redmine::start();
    redmine.user();
    redmine.answer_once("/trackers.json", 500, json!({}));
    redmine.work();
    redmine.ledger();
    let machine = machine(&redmine);
    let bench = open(&machine, cx);
    assert!(bench.click_shows(cx, "nav-settings", "settings-lists-loading"));
    bench.wait_for(cx, "settings-lists-error");
    bench.click(cx, WORK);
    bench.retype(cx, "settings-hours", "6");
    bench.click(cx, "settings-lists-retry");
    bench.until(cx, "the lists are there", |b, cx| {
        !b.has(cx, "settings-lists-error") && !b.has(cx, "settings-lists-loading")
    });
    assert_eq!(
        bench.label(cx, "settings-hours"),
        "6",
        "what was typed stays"
    );
    bench.click(cx, AI);
    assert_eq!(bench.label(cx, "settings-tracker"), "Task");

    // Everything can be reached in the smallest window.
    bench.resize(cx, 800., 500.);
    for tab in [ACCOUNT, WORK, AI, APP] {
        bench.click(cx, tab);
    }
    bench.click(cx, AI);
    let last = |cx: &mut TestAppContext| bench.find(cx, "profile-save-notes").unwrap().bounds();
    assert!(f32::from(last(cx).bottom()) > 500., "further down");
    bench.scroll(cx, "page-settings", -5000.);
    let (last, bar) = (last(cx), bench.find(cx, "settings-save").unwrap().bounds());
    assert!(last.bottom() <= bar.top(), "{last:?} above {bar:?}");
    assert!(f32::from(last.right()) <= 800.);
    assert!(f32::from(bar.bottom()) <= 500. && f32::from(bar.right()) <= 800.);
}

#[gpui_kit::test]
async fn discover_leave_types(cx: &mut TestAppContext) {
    let (redmine, machine) = ready();
    let project = |id: u32, name: &str| json!({"id": id, "name": name});
    let projects = [
        project(1, "Dự án thử"),
        project(108, "Annual Leave"),
        project(110, "Unpaid Leave"),
    ];
    let projects = json!({"projects": projects, "total_count": 3});
    redmine.answer("/projects.json", 200, projects);
    let bench = open(&machine, cx);
    open_tab(&bench, cx, WORK);
    assert!(bench.has(cx, "settings-leave-none"));
    bench.click(cx, "settings-leave-find");
    bench.wait_for(cx, element("leave-days", "annual"));
    assert!(
        bench
            .label(cx, "settings-leave-note")
            .contains("2 loại nghỉ")
    );
    assert_eq!(bench.label(cx, element("leave-days", "annual")), "12");
    assert_eq!(
        bench.label(cx, element("leave-days", "unpaid")),
        "",
        "no limit"
    );
    assert_eq!(
        bench.label(cx, element("leave-activity", "annual")),
        "Annual leave"
    );
    assert!(saved(&machine).leave_types.is_empty(), "not before saving");

    bench.retype(cx, "settings-leave-name", "BE - Tên");
    assert!(
        bench
            .label(cx, "settings-leave-example")
            .contains("BE - Tên xin nghỉ")
    );
    bench.retype(cx, element("leave-days", "annual"), "nhiều");
    bench.click_ready(cx, "settings-save");
    bench.wait_for(cx, "settings-error");
    bench.retype(cx, element("leave-days", "annual"), "14.5");
    bench.click(cx, element("leave-activity", "annual"));
    bench.click(cx, element("leave-activity", "annual-0"));
    save(&bench, cx);
    let settings = saved(&machine);
    assert_eq!(settings.leave_name, "BE - Tên");
    let annual = &settings.leave_types[0];
    assert_eq!(
        (annual.days_per_year, annual.activity_id),
        (Some(14.5), None)
    );
    assert_eq!(settings.leave_types[1].days_per_year, None);
}

#[gpui_kit::test]
async fn tools_and_suggestions(cx: &mut TestAppContext) {
    let (_redmine, machine) = ready();
    let machine = machine.with_agent(
        &json!({"parent_rule": {"description": "Epic"}, "subtask_tracker_id": 3}),
        0,
    );
    let bench = open(&machine, cx);
    open_tab(&bench, cx, AI);
    bench.wait_for(cx, "settings-tool-uvx");
    let said = bench.label(cx, "settings-tool-uvx");
    assert!(
        said.contains("Chưa cài") && said.contains("astral.sh"),
        "{said}"
    );
    assert!(!bench.label(cx, "settings-tool-claude").contains("Chưa cài"));

    // The test runs what is saved: not while the agent on screen is another one.
    bench.click(cx, "settings-agent-1");
    assert!(bench.label(cx, "settings-tool-agy").contains("Chưa cài"));
    let test = bench.find(cx, "settings-ai-test").unwrap();
    assert_eq!(test.disabled(), Some(true));
    bench.click(cx, "settings-agent-0");
    let test = bench.find(cx, "settings-ai-test").unwrap();
    assert_ne!(test.disabled(), Some(true));

    bench.click_ready(cx, "profile-run");
    bench.wait_for(cx, "profile-apply");
    assert_eq!(bench.label(cx, "profile-apply"), "Dùng gợi ý: tracker Bug");
    bench.click(cx, "profile-apply");
    assert_eq!(bench.label(cx, "settings-tracker"), "Bug");
    assert!(!bench.has(cx, "profile-apply"));
    assert_eq!(
        saved(&machine).subtask_tracker_id,
        Some(2),
        "not before saving"
    );
    save(&bench, cx);
    assert_eq!(saved(&machine).subtask_tracker_id, Some(3));
}

#[gpui_kit::test]
async fn settings_use_the_whole_page(cx: &mut TestAppContext) {
    let (_redmine, machine) = ready();
    for (width, columns) in [(1600., 2), (1280., 2), (800., 1)] {
        let bench = machine.open_sized(cx, width, 800.);
        for tab in [ACCOUNT, WORK, AI, APP] {
            open_tab(&bench, cx, tab);
            let page = bench.find(cx, "page-settings").unwrap().bounds();
            let mut card = |n: usize| bench.find(cx, ("settings-card", n)).unwrap().bounds();
            let (first, second) = (card(0), card(1));
            let right = if columns == 2 { second } else { first };
            assert!(
                page.right() - right.right() < px(32.),
                "{tab} at {width}: {right:?} in {page:?}"
            );
            assert!(right.right() <= page.right(), "{tab} at {width}");
            if columns == 2 {
                assert!(
                    (first.top() - second.top()).abs() < px(1.),
                    "{tab}: side by side"
                );
                assert!((first.size.width - second.size.width).abs() < px(1.));
            } else {
                assert!(second.top() >= first.bottom(), "{tab}: one below the other");
            }
        }
    }
}
