//! Leave: asked for from a day, and counted over the year.

use chrono::{Datelike as _, Days, NaiveDate};
use gpui_kit::TestAppContext;
use serde_json::{Value, json};

use crate::model::calendar::today;
use crate::report_ui_tests::{element, machine};
use crate::test_support::{Bench, Issues, Machine, Redmine, day_id, day_of_month};

fn kinds() -> Value {
    json!([
        {"key": "annual", "label": "Nghỉ phép năm", "project_id": 108, "project_name": "Annual Leave",
         "activity_id": 11, "verb": "xin nghỉ phép", "days_per_year": 1.5},
        {"key": "sick", "label": "Nghỉ đột xuất", "project_id": 109, "project_name": "Sick Leave",
         "activity_id": 12, "verb": "xin nghỉ đột xuất"},
    ])
}

/// Redmine with HR's parent for annual leave this month, and none for sick leave.
fn hr() -> (Redmine, Issues) {
    let redmine = Redmine::start();
    redmine.user();
    let issues = redmine.work();
    let month = day_of_month(1).format("%m.%Y");
    issues.add_in(108, 80, &format!("Xin nghỉ phép Tháng {month}"), None);
    (redmine, issues)
}

fn ready(redmine: &Redmine) -> Machine {
    machine(redmine).settings(json!({"leave_types": kinds(), "leave_name": "BE - Tên"}))
}

fn open_form(bench: &Bench, cx: &mut TestAppContext, day: u32) {
    bench.wait_for(cx, day_id(day));
    bench.click(cx, day_id(day));
    bench.click(cx, "day-leave");
}

fn dated(date: NaiveDate) -> String {
    date.format("%d/%m/%Y").to_string()
}

#[gpui_kit::test]
async fn request_leave_then_see_it(cx: &mut TestAppContext) {
    let (redmine, issues) = hr();
    let ledger = redmine.ledger();
    let bench = ready(&redmine).open(cx);
    open_form(&bench, cx, 1);
    bench.click_ready(cx, "leave-submit");
    bench.wait_for(cx, "write-confirm");
    assert_eq!(ledger.posts(), 0);
    bench.click(cx, "write-ack");
    bench.click_ready(cx, "write-confirm");
    bench.wait_for(cx, "write-close");
    bench.click(cx, "write-close");
    assert!(!bench.has(cx, "leave-submit"), "the form is done with");
    let made = &issues.created()[0];
    let day = day_of_month(1);
    assert_eq!(
        made["subject"],
        format!("BE - Tên xin nghỉ phép ngày {}", dated(day))
    );
    assert_eq!(made["parent"]["id"], 80);
    bench.until(cx, "the calendar shows leave", |b, cx| {
        b.label(cx, day_id(1)).contains("Nghỉ phép")
    });

    bench.click(cx, "nav-leave");
    bench.wait_for(cx, element("leave-day", &format!("{day}-annual")));
    assert_eq!(
        bench.label(cx, "balance-annual"),
        "Nghỉ phép năm: đã nghỉ 1 trên 1.5 ngày, còn 0.5 ngày"
    );
}

#[gpui_kit::test]
async fn leave_needs_settings_and_a_confirm(cx: &mut TestAppContext) {
    let (redmine, _) = hr();
    let ledger = redmine.ledger();
    let bench = machine(&redmine).open(cx);
    open_form(&bench, cx, 1);
    let said = bench.label(cx, "leave-none");
    assert!(said.contains("Chưa có loại nghỉ"), "{said}");
    assert!(!bench.has(cx, "leave-submit"));
    bench.click(cx, "leave-open-settings");
    assert!(bench.has(cx, "page-settings"));

    let bench = ready(&redmine).open(cx);
    open_form(&bench, cx, 1);
    bench.click_ready(cx, "leave-submit");
    bench.wait_for(cx, "write-confirm");
    bench.click(cx, "write-cancel");
    assert_eq!(ledger.posts(), 0, "asked, not sent");
    assert!(bench.has(cx, "leave-submit"), "the form is kept");
    bench.click(cx, "leave-cancel");
    assert!(!bench.has(cx, "leave-submit") && bench.has(cx, "day-leave"));
}

#[gpui_kit::test]
async fn the_leave_form_shows_what_it_will_make(cx: &mut TestAppContext) {
    let (redmine, _) = hr();
    // Half a day was taken on the 1st, a whole one on the 2nd.
    let (first, second) = (day_of_month(1), day_of_month(2));
    let ledger = redmine.logged(&[(first, 700, 4.0, ""), (second, 701, 8.0, "")]);
    ledger.leave(&[600, 601]);
    let bench = ready(&redmine).settings(json!({"leave_name": ""})).open(cx);
    open_form(&bench, cx, 1);
    bench.wait_for(cx, "leave-blocked");
    let why = bench.label(cx, "leave-blocked");
    assert!(why.contains("chỉ xin thêm được 4h"), "{why}");
    let submit = bench.find(cx, "leave-submit").unwrap();
    assert_eq!(submit.disabled(), Some(true));
    assert!(bench.has(cx, "leave-name-hint"), "no name in Settings yet");
    // Over the 1.5 days a year: said, and still allowed.
    bench.click(cx, "leave-span-2");
    assert!(!bench.has(cx, "leave-blocked"));
    let left = bench.label(cx, "leave-balance");
    assert!(
        left.contains("còn 0 ngày") && left.contains("vượt 0.5 ngày"),
        "{left}"
    );
    let named = format!("xin nghỉ phép chiều ngày {}", dated(first));
    assert_eq!(bench.label(cx, "leave-subject"), named);
    bench.wait_for(cx, "leave-parent");
    bench.until(cx, "the month's parent is found", |b, cx| {
        b.label(cx, "leave-parent").contains("#80")
    });
    assert!(bench.label(cx, "leave-submit").contains("4h"));

    // The other kind has no parent this month.
    bench.click(cx, "leave-kind-1");
    assert!(bench.label(cx, "leave-subject").contains("đột xuất"));
    bench.until(cx, "why it cannot be asked for", |b, cx| {
        b.label(cx, "leave-parent").contains("Chưa có task cha")
    });
    let submit = bench.find(cx, "leave-submit").unwrap();
    assert_eq!(submit.disabled(), Some(true));

    // The user's own name for it stays, whatever is chosen next.
    bench.click(cx, "leave-kind-0");
    bench.retype(cx, "leave-subject", "Nghỉ cưới");
    bench.click(cx, "leave-span-1");
    assert_eq!(bench.label(cx, "leave-subject"), "Nghỉ cưới");
    bench.click_ready(cx, "leave-submit");
    bench.wait_for(cx, "write-confirm");
    bench.click(cx, "write-ack");
    bench.click_ready(cx, "write-confirm");
    bench.wait_for(cx, "write-close");
    let entry = ledger.entries().last().unwrap().clone();
    assert_eq!(entry["hours"], 4.0);
    assert_eq!(entry["comments"], "Nghỉ phép năm nửa ngày");
}

#[gpui_kit::test]
async fn balances_by_year(cx: &mut TestAppContext) {
    // Redmine is down, then back.
    let (redmine, _) = hr();
    redmine.answer_once("/time_entries.json", 500, json!({}));
    redmine.answer_once("/time_entries.json", 500, json!({}));
    let last_year = day_of_month(1).with_day(1).unwrap() - Days::new(400);
    let day = NaiveDate::from_ymd_opt(today().year() - 1, 3, 2).unwrap();
    let ledger = redmine.logged(&[(last_year, 700, 8.0, ""), (day, 701, 4.0, "")]);
    ledger.leave(&[600, 601]);
    let bench = ready(&redmine).open(cx);
    // The calendar takes the first refusal.
    bench.wait_for(cx, "calendar-error");
    assert!(
        bench.click_shows(cx, "nav-leave", "leave-loading"),
        "loading is not empty"
    );
    bench.wait_for(cx, "leave-error");
    assert!(!bench.has(cx, "leave-days-empty"));
    bench.click(cx, "leave-retry");
    bench.wait_for(cx, "leave-days-empty");
    assert_eq!(bench.label(cx, "leave-year"), today().year().to_string());
    assert_eq!(
        bench.label(cx, "balance-sick"),
        "Nghỉ đột xuất: đã nghỉ 0 trên 4 ngày, còn 4 ngày"
    );

    bench.click(cx, "leave-previous");
    bench.wait_for(cx, element("leave-day", &format!("{day}-annual")));
    let said = bench.label(cx, element("leave-day", &format!("{day}-annual")));
    assert!(said.contains("Nửa ngày") && said.contains("#701"), "{said}");
    bench.click(cx, "leave-this-year");
    bench.wait_for(cx, "leave-days-empty");
    let asked = redmine.asked("/time_entries.json");
    bench.click(cx, "leave-refresh");
    bench.until(cx, "read again", |_, _| {
        redmine.asked("/time_entries.json") > asked
    });

    // No kind of leave yet.
    let (redmine, _) = hr();
    redmine.ledger();
    let bench = machine(&redmine).open(cx);
    bench.click(cx, "nav-leave");
    let said = bench.label(cx, "leave-none");
    assert!(said.contains("Tìm trên Redmine"), "{said}");
    bench.click(cx, "leave-open-settings");
    assert!(bench.has(cx, "page-settings"));
}
