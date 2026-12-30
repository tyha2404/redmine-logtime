//! What the result shows and what can be changed in it.

use gpui_kit::TestAppContext;
use serde_json::json;

use crate::report_ui_tests::{TASK, analysed, analysis, element, machine, redmine, row};
use crate::test_support::{Bench, day_id, day_of_month};

const KNOWN: [&str; 2] = ["Sửa feedback công nợ", "Review Module Sự kiện"];
const NEW: [&str; 2] = ["Viết tài liệu API", "Dựng môi trường staging"];

/// The first of the month reported with `lines` in its panel and quick matched.
fn quick_match(bench: &Bench, cx: &mut TestAppContext, lines: &[&str]) {
    bench.wait_for(cx, day_id(1));
    bench.click(cx, day_id(1));
    bench.click(cx, "day-report");
    bench.click(cx, "report-text");
    let text: Vec<String> = lines.iter().map(|l| format!("- {l}")).collect();
    bench.type_text(cx, &text.join("\n"));
    bench.click(cx, "report-quick");
    bench.wait_for(cx, "report-summary");
}

#[gpui_kit::test]
async fn quick_match_keeps_the_old_results(cx: &mut TestAppContext) {
    let redmine = redmine();
    let ledger = redmine.ledger();
    let machine = machine(&redmine).remembers(&KNOWN);
    let day = day_of_month(1).to_string();
    let (total, notes) = (element("day-total", &day), element("day-notes", &day));

    // Unknown work: its share of the day stays free, whatever is unticked.
    let bench = machine.open_sized(cx, 1280., 1600.);
    quick_match(&bench, cx, &[KNOWN[0], KNOWN[1], NEW[0], NEW[1]]);
    assert_eq!(bench.label(cx, total.clone()), "4h / 8h");
    let said = bench.label(cx, notes.clone());
    assert!(
        said.contains("Còn 2 việc chưa nhận ra: “Viết tài liệu API”, “Dựng môi trường staging”."),
        "{said}"
    );
    let first = bench.rows(cx);
    assert_eq!(first.len(), 2);
    assert_eq!(bench.label(cx, element("hours", &first[1])), "2");
    bench.click(cx, element("tick", &first[0]));
    assert_eq!(bench.label(cx, element("hours", &first[1])), "4");
    assert_eq!(bench.label(cx, total.clone()), "4h / 8h");

    // The user fills the day and writes it.
    bench.click(cx, element("tick", &first[0]));
    for id in &first {
        bench.retype(cx, element("hours", id), "4");
    }
    assert_eq!(bench.label(cx, total.clone()), "8h / 8h");
    assert!(
        bench
            .label(cx, notes.clone())
            .contains("Còn 2 việc chưa nhận ra")
    );
    bench.click_ready(cx, "report-write");
    bench.wait_for(cx, "write-confirm");
    bench.click(cx, "write-ack");
    bench.click_ready(cx, "write-confirm");
    bench.wait_for(cx, "write-close");
    bench.click(cx, "write-close");
    bench.until(cx, "the calendar is up to date", |b, cx| {
        b.has(cx, day_id(1)) && b.label(cx, day_id(1)) == "Ngày 1: 8h, Đủ giờ"
    });
    assert_eq!(ledger.entries().len(), 2);
}

#[gpui_kit::test]
async fn quick_match_leaves_room_for_leave(cx: &mut TestAppContext) {
    let redmine = redmine();
    redmine.ledger();
    let bench = machine(&redmine)
        .remembers(&KNOWN)
        .open_sized(cx, 1280., 1600.);
    quick_match(&bench, cx, &[KNOWN[0], "nghỉ buổi sáng"]);
    let day = day_of_month(1).to_string();
    assert_eq!(bench.label(cx, element("day-total", &day)), "4h / 8h");
    let said = bench.label(cx, element("day-notes", &day));
    assert!(
        said.contains("Báo cáo có nghỉ phép, chưa ghi. Dùng Xin nghỉ trên Lịch tháng."),
        "{said}"
    );
    assert!(!said.contains("chưa nhận ra"), "{said}");
}

#[gpui_kit::test]
async fn pick_an_activity(cx: &mut TestAppContext) {
    let redmine = redmine();
    let ledger = redmine.ledger();
    let leave = json!([{"key": "annual", "label": "Nghỉ phép năm", "project_id": 108, "activity_id": 11,
                        "verb": "xin nghỉ phép"}]);
    let bench = machine(&redmine)
        .settings(json!({ "leave_types": leave }))
        .with_agent(&analysis(Some(42)), 0)
        .open(cx);
    analysed(&bench, cx);
    bench.click(cx, element("task", &row(day_of_month(1))));
    bench.wait_for(cx, "activity");
    assert_eq!(bench.label(cx, "activity"), "Mặc định (Development)");
    bench.click(cx, "activity");
    // Default, Development, Meeting; the leave activity is not offered.
    assert!(bench.has(cx, "activity-2") && !bench.has(cx, "activity-3"));
    bench.click(cx, "activity-2");
    assert_eq!(bench.label(cx, "activity"), "Meeting");
    bench.click(cx, "editor-done");
    bench.click_ready(cx, "report-write");
    bench.wait_for(cx, "write-confirm");
    bench.click(cx, "write-ack");
    bench.click_ready(cx, "write-confirm");
    bench.wait_for(cx, "write-close");
    assert_eq!(ledger.entries()[0]["activity"]["id"], 10);
}

#[gpui_kit::test]
async fn tick_everything_or_only_what_has_a_parent(cx: &mut TestAppContext) {
    let redmine = redmine();
    redmine.ledger();
    let day = day_of_month(1);
    let mut two = analysis(Some(42));
    two["tasks"].as_array_mut().unwrap().push(json!({
        "key": "t2", "text": "Việc mới", "parent_issue_id": null, "existing_subtask_id": null,
        "days": [{"date": day, "weight": 1.0}],
    }));
    let bench = machine(&redmine).with_agent(&two, 0).open(cx);
    analysed(&bench, cx);
    assert!(bench.has(cx, "report-blocker"));
    bench.click(cx, "report-drop-parentless");
    assert!(!bench.has(cx, "report-blocker") && !bench.has(cx, "report-drop-parentless"));
    assert_eq!(
        bench.label(cx, element("hours", &row(day))),
        "4",
        "not given the freed hours"
    );
    assert_eq!(bench.label(cx, "report-all"), "Chọn tất cả");
    bench.click(cx, "report-all");
    assert_eq!(bench.label(cx, "report-all"), "Bỏ chọn tất cả");
    bench.click(cx, "report-all");
    assert!(
        bench
            .label(cx, "report-blocker")
            .contains("Không có giờ nào")
    );
}

#[gpui_kit::test]
async fn the_result_says_what_it_left_out(cx: &mut TestAppContext) {
    let redmine = redmine();
    // The task is on Redmine for the 1st already.
    redmine.logged(&[(day_of_month(1), 44, 3.0, TASK)]);
    let today = chrono::Local::now().date_naive();
    let tomorrow = today + chrono::Days::new(1);
    let mut view = analysis(Some(42));
    view["period_to"] = json!(tomorrow);
    view["tasks"][0]["existing_subtask_id"] = json!(44);
    view["tasks"].as_array_mut().unwrap().push(json!({
        "key": "t2", "text": "Họp khách hàng", "parent_issue_id": 43, "existing_subtask_id": null,
        "parent_confidence": 0.9,
        "days": [{"date": today, "weight": 1.0, "source": "report"}, {"date": tomorrow, "weight": 1.0, "source": "report"}],
    }));
    let recurring = json!([{"id": "daily", "issue_id": 9, "label": "#9 Họp daily", "hours": 0.5, "weekdays": []}]);
    let bench = machine(&redmine)
        .settings(json!({ "recurring": recurring }))
        .with_agent(&view, 0)
        .open_sized(cx, 1280., 4000.);
    analysed(&bench, cx);
    assert!(bench.label(cx, "report-questions").contains("dự án nào"));
    let skipped = bench.label(cx, "report-skipped");
    assert!(
        skipped.contains(TASK) && skipped.contains(&day_of_month(1).format("%d/%m").to_string()),
        "{skipped}"
    );
    let future = tomorrow.format("%d/%m").to_string();
    assert!(
        bench
            .label(cx, "report-summary")
            .contains(&format!("Bỏ qua {future} vì chưa tới"))
    );
    // Every past day but the reported ones is pointed out, and its stand-up starts unticked.
    let missed = day_of_month(2);
    if missed < today {
        let said = bench.label(cx, "report-missing");
        assert!(said.contains(&missed.format("%d/%m").to_string()), "{said}");
        assert!(said.contains("Xin nghỉ"), "{said}");
        let notes = bench.label(cx, element("day-notes", &missed.to_string()));
        assert!(notes.contains("Không có báo cáo"), "{notes}");
        let id = format!("rec|daily|{missed}");
        assert!(!bench.ticked(cx, element("tick", &id)));
    }
}

#[gpui_kit::test]
async fn the_result_explains_its_choices(cx: &mut TestAppContext) {
    let redmine = redmine();
    redmine.ledger();
    let mut unsure = analysis(Some(42));
    unsure["tasks"][0]["parent_confidence"] = json!(0.5);
    unsure["tasks"][0]["parent_reason"] = json!("Cùng tên module");
    let machine = machine(&redmine).with_agent(&unsure, 0);
    let bench = machine.open(cx);
    bench.click(cx, "nav-report");
    assert!(
        bench
            .label(cx, "report-profile-hint")
            .contains("Phân tích cấu trúc Redmine")
    );
    analysed(&bench, cx);
    let id = row(day_of_month(1));
    assert_eq!(bench.label(cx, element("conf", &id)), "50%");
    assert!(
        bench
            .label(cx, element("problem", &id))
            .contains("không chắc chắn")
    );
    bench.click(cx, element("task", &id));
    assert_eq!(bench.label(cx, "parent-reason"), "Cùng tên module");

    // The same work once it has been written before.
    let machine = machine.remembers(&[TASK]);
    let again = machine.open(cx);
    again.click(cx, "nav-report");
    again.click(cx, "report-analyze");
    again.until(cx, "analysed again", |b, cx| {
        b.has(cx, element("conf", &id)) && b.label(cx, element("conf", &id)) == "Đã nhớ"
    });
}

#[gpui_kit::test]
async fn find_a_task_without_accents(cx: &mut TestAppContext) {
    let redmine = redmine();
    // Logged on #44 lately: its parent #42 is offered before anything is typed.
    redmine.logged(&[(day_of_month(1), 44, 1.0, "")]);
    let bench = machine(&redmine).with_agent(&analysis(None), 0).open(cx);
    analysed(&bench, cx);
    let id = row(day_of_month(1));
    bench.click(cx, element("task", &id));
    bench.click(cx, "parent");
    bench.wait_for(cx, "parent-pick-42");
    assert!(!bench.has(cx, "parent-pick-43"), "only what was logged on");

    bench.type_text(cx, "cong no");
    assert!(bench.has(cx, "parent-pick-42"));
    bench.until(cx, "Redmine answered", |b, cx| {
        !b.has(cx, "parent-searching")
    });
    assert!(!bench.has(cx, "parent-pick-44"), "a sub-task is no parent");

    bench.press(cx, "escape");
    assert!(!bench.has(cx, "parent-input"), "Esc closes the list");
    assert!(bench.has(cx, "report-blocker"), "and picks nothing");

    // By number, found on Redmine, picked with the keys.
    bench.click(cx, "parent");
    bench.type_text(cx, "#43");
    bench.wait_for(cx, "parent-pick-43");
    bench.press(cx, "down");
    bench.press(cx, "up");
    bench.press(cx, "enter");
    assert!(!bench.has(cx, "parent-input"));
    assert!(bench.label(cx, "parent").contains("#43"));
}
