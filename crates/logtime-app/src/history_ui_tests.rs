//! "Lịch sử ghi": every write, and what is left of it.

use gpui_kit::{SharedString, TestAppContext};
use logtime_engine::Store;
use logtime_service::model::{IssueRename, OpPayload, OpStatus, PlanItem, SubtaskDraft, Target};

use crate::report_ui_tests::{analysed, analysis, machine, redmine};
use crate::test_support::{Bench, Machine, day_id, day_of_month};

fn entry(id: &str, hours: f64) -> OpPayload {
    OpPayload::CreateTimeEntry(PlanItem {
        id: id.into(),
        date: day_of_month(1),
        target: Target::Issue {
            issue_id: 42,
            label: "#42 Quản lý công nợ".into(),
        },
        hours,
        activity_id: Some(9),
        comments: format!("Việc {id}"),
        kind: Default::default(),
    })
}

fn subtask(key: &str) -> OpPayload {
    OpPayload::CreateSubtask(SubtaskDraft {
        key: key.into(),
        parent_id: 42,
        parent_subject: "Quản lý công nợ".into(),
        project_id: 1,
        project_name: "Dự án thử".into(),
        tracker_id: 2,
        subject: "Viết tài liệu".into(),
        start_date: None,
        custom_fields: Vec::new(),
    })
}

/// The app's history, as earlier runs left it.
struct Past {
    store: Store,
    url: String,
}

impl Past {
    fn of(machine: &Machine) -> Self {
        // Creates the folders.
        let url = machine.service().settings().redmine_url;
        let store = Store::open(&machine.paths().database_file()).unwrap();
        Self { store, url }
    }

    fn batch(&self, label: &str, ops: &[(OpPayload, OpStatus, Option<&str>)]) -> i64 {
        let payloads: Vec<_> = ops.iter().map(|(p, ..)| p.clone()).collect();
        let id = self
            .store
            .create_batch(label, &self.url, &payloads)
            .unwrap();
        let batch = self.store.batch(id).unwrap();
        for (op, (_, status, error)) in batch.ops.iter().zip(ops) {
            self.store.set_op(op.id, *status, None, *error).unwrap();
        }
        id
    }
}

fn batch(id: i64) -> (&'static str, usize) {
    ("batch", id as usize)
}

/// What a line of the open batch says.
fn lines(bench: &Bench, cx: &mut TestAppContext, count: usize) -> String {
    let ids = (0..count).map(|n| SharedString::from(format!("history-op-{n}")));
    let lines: Vec<_> = ids.map(|id| bench.label(cx, id)).collect();
    lines.join("\n")
}

#[gpui_kit::test]
async fn batches_newest_first(cx: &mut TestAppContext) {
    let machine = machine(&redmine());
    let past = Past::of(&machine);
    let old = past.batch("3 logtime", &[(entry("a", 8.0), OpStatus::Done, None)]);
    for _ in 0..60 {
        past.batch("ở giữa", &[(entry("b", 1.0), OpStatus::Done, None)]);
    }
    let ops = [
        (entry("c", 2.0), OpStatus::Done, None),
        (
            entry("d", 1.5),
            OpStatus::Failed,
            Some("Redmine từ chối dữ liệu: Hours is invalid"),
        ),
    ];
    let new = past.batch("2 logtime, 01/12", &ops);
    let bench = machine.open(cx);
    bench.click(cx, "nav-history");
    bench.wait_for(cx, batch(new));
    let head = bench.label(cx, batch(new));
    assert!(head.contains("2 logtime, 01/12"), "{head}");
    assert!(
        head.contains("1 đã ghi") && head.contains("1 lỗi"),
        "{head}"
    );
    // The newest one is open.
    let said = lines(&bench, cx, 2);
    assert!(said.contains("2h vào #42 Quản lý công nợ"), "{said}");
    assert!(said.contains("Hours is invalid"), "{said}");
    assert!(bench.label(cx, "history-url").contains(&past.url));

    // Above the ones before it.
    let top = |cx: &mut TestAppContext, id: i64| bench.find(cx, batch(id)).unwrap().bounds().top();
    assert!(top(cx, new) < top(cx, new - 1));

    // The oldest are a click away.
    assert!(!bench.has(cx, batch(old)));
    bench.scroll(cx, "history-list", -100_000.);
    bench.click(cx, "history-more");
    bench.until(cx, "every batch is listed", |b, cx| b.has(cx, batch(old)));
}

#[gpui_kit::test]
async fn retry_and_resume(cx: &mut TestAppContext) {
    let redmine = redmine();
    let ledger = redmine.ledger();
    let machine = machine(&redmine);
    let past = Past::of(&machine);
    let ops = [
        (entry("a", 1.0), OpStatus::Done, None),
        (entry("b", 2.0), OpStatus::Failed, Some("từ chối")),
    ];
    let failed = past.batch("lỗi một mục", &ops);
    let ops = [
        (entry("c", 1.0), OpStatus::Done, None),
        (entry("d", 0.5), OpStatus::Pending, None),
    ];
    let cut = past.batch("bị cắt ngang", &ops);
    let bench = machine.open(cx);
    bench.click(cx, "nav-history");
    bench.wait_for(cx, batch(cut));
    assert!(bench.label(cx, batch(cut)).contains("bị gián đoạn"));
    assert!(!bench.has(cx, "history-retry-failed"));
    bench.click(cx, "history-resume");
    bench.until(cx, "the rest is written", |b, cx| {
        !b.label(cx, batch(cut)).contains("bị gián đoạn")
    });
    assert_eq!(ledger.entries().len(), 1, "only what was left");
    assert_eq!(ledger.entries()[0]["hours"], 0.5);

    bench.click(cx, batch(failed));
    assert_eq!(bench.label(cx, "history-retry-failed"), "Thử lại 1 mục lỗi");
    ledger.slow(std::time::Duration::from_millis(400));
    bench.click(cx, "history-retry-failed");
    // A second click while it runs writes nothing more.
    let running = bench.find(cx, "history-retry-failed").unwrap();
    assert_eq!(running.disabled(), Some(true));
    bench.until(cx, "the retry is done", |b, cx| {
        b.label(cx, batch(failed)).contains("2 đã ghi")
    });
    assert_eq!(ledger.posts(), 2);
    bench.until(cx, "nothing is left to retry", |b, cx| {
        !b.has(cx, "history-retry-failed")
    });
}

#[gpui_kit::test]
async fn a_retry_counts_as_writing_from_the_click_on(cx: &mut TestAppContext) {
    let redmine = redmine();
    redmine.ledger();
    let machine = machine(&redmine);
    let past = Past::of(&machine);
    let failed = past.batch(
        "lỗi",
        &[(entry("a", 1.0), OpStatus::Failed, Some("từ chối"))],
    );
    let bench = machine.open(cx);
    bench.click(cx, "nav-history");
    bench.wait_for(cx, batch(failed));
    bench.wait_for(cx, "history-retry-failed");
    let why = bench.right_after(cx, "history-retry-failed", crate::leaving::why_no_restart);
    assert!(why.is_some_and(|why| why.contains("Đang ghi")), "{why:?}");
    bench.until(cx, "it is over", |_, cx| {
        cx.update(|cx| crate::leaving::why_no_restart(cx).is_none())
    });
}

#[gpui_kit::test]
async fn retry_from_the_list(cx: &mut TestAppContext) {
    let redmine = redmine();
    let ledger = redmine.ledger();
    let bench = machine(&redmine)
        .with_agent(&analysis(Some(42)), 0)
        .open(cx);
    analysed(&bench, cx);
    ledger.refuse(1);
    bench.click_ready(cx, "report-write");
    bench.wait_for(cx, "write-confirm");
    bench.click(cx, "write-ack");
    bench.click_ready(cx, "write-confirm");
    bench.wait_for(cx, "write-close");
    bench.click(cx, "write-close");

    bench.click(cx, "nav-history");
    bench.wait_for(cx, "history-retry-failed");
    bench.click(cx, "history-retry-failed");
    bench.until(cx, "it is written", |b, cx| {
        !b.has(cx, "history-retry-failed")
    });
    assert_eq!(ledger.entries().len(), 1);
    bench.click(cx, "nav-calendar");
    bench.until(cx, "the day is full", |b, cx| {
        b.has(cx, day_id(1)) && b.label(cx, day_id(1)) == "Ngày 1: 8h, Đủ giờ"
    });
}

#[gpui_kit::test]
async fn two_places_one_batch(cx: &mut TestAppContext) {
    let redmine = redmine();
    let ledger = redmine.ledger();
    let bench = machine(&redmine)
        .with_agent(&analysis(Some(42)), 0)
        .open(cx);
    // The history was read before the write.
    bench.click(cx, "nav-history");
    bench.wait_for(cx, "history-empty");
    analysed(&bench, cx);
    ledger.refuse(1);
    bench.click_ready(cx, "report-write");
    bench.wait_for(cx, "write-confirm");
    bench.click(cx, "write-ack");
    bench.click_ready(cx, "write-confirm");
    bench.wait_for(cx, "write-history");
    let said = bench.label(cx, "write-title");
    assert!(said.contains("1 mục lỗi"), "{said}");
    bench.click(cx, "write-history");
    bench.wait_for(cx, "history-retry-failed");
    let said = lines(&bench, cx, 2);
    assert!(said.contains("Hours is invalid"), "{said}");

    // Written from the history: the report must not offer it again.
    bench.click(cx, "history-retry-failed");
    bench.until(cx, "it is written", |b, cx| {
        !b.has(cx, "history-retry-failed")
    });
    bench.click(cx, "nav-report");
    assert!(!bench.has(cx, "report-summary"), "nothing left to write");
    assert_eq!(ledger.entries().len(), 1);
}

#[gpui_kit::test]
async fn history_loads_fails_and_shows_old_states(cx: &mut TestAppContext) {
    let machine = machine(&redmine());
    let past = Past::of(&machine);
    let rename = OpPayload::RenameIssue(IssueRename {
        issue_id: 77,
        before: "Tên cũ".into(),
        after: "Tên mới".into(),
    });
    let ops = [
        (entry("a", 1.0), OpStatus::Undone, None),
        (entry("b", 1.0), OpStatus::Replaced, None),
        (rename, OpStatus::Done, None),
    ];
    let old = past.batch("bản cũ", &ops);
    let bench = machine.open(cx);
    // The history cannot be read for a while.
    let raw = rusqlite::Connection::open(machine.paths().database_file()).unwrap();
    raw.execute_batch("ALTER TABLE ops RENAME TO ops_away")
        .unwrap();
    assert!(
        bench.click_shows(cx, "nav-history", "history-loading"),
        "loading is not empty"
    );
    bench.wait_for(cx, "history-error");
    let said = bench.label(cx, "history-error");
    assert!(!said.contains("ops"), "no technical words: {said}");
    assert!(!bench.has(cx, "history-empty"));

    raw.execute_batch("ALTER TABLE ops_away RENAME TO ops")
        .unwrap();
    bench.click(cx, "history-reload");
    bench.wait_for(cx, batch(old));
    let head = bench.label(cx, batch(old));
    assert!(head.contains("1 đã hoàn tác"), "{head}");
    assert!(head.contains("1 chuyển sang lần ghi sau"), "{head}");
    let said = lines(&bench, cx, 3);
    assert!(said.contains("Đổi tên #77: “Tên cũ” → “Tên mới”"), "{said}");
    assert!(said.contains("chuyển sang lần ghi sau"), "{said}");
    assert!(!bench.has(cx, "history-retry-failed") && !bench.has(cx, "history-resume"));
}

#[gpui_kit::test]
async fn refused_fields_are_asked_before_retry(cx: &mut TestAppContext) {
    let redmine = crate::test_support::Redmine::start();
    redmine.user();
    let issues = redmine.work();
    issues.need_a_field();
    let ledger = redmine.ledger();
    let machine = machine(&redmine);
    let ops = [
        (
            subtask("k1"),
            OpStatus::Failed,
            Some("Redmine từ chối dữ liệu: Epic type cannot be blank"),
        ),
        (
            OpPayload::CreateTimeEntry(PlanItem {
                id: "a".into(),
                date: day_of_month(1),
                target: Target::NewSubtask { key: "k1".into() },
                hours: 2.0,
                activity_id: Some(9),
                comments: String::new(),
                kind: Default::default(),
            }),
            OpStatus::Failed,
            Some("Task con chưa được tạo nên chưa ghi được logtime này."),
        ),
    ];
    Past::of(&machine).batch("thiếu trường", &ops);
    let bench = machine.open(cx);
    bench.click(cx, "nav-history");
    bench.wait_for(cx, "history-retry-failed");
    let said = lines(&bench, cx, 2);
    assert!(said.contains("Epic type cannot be blank"), "{said}");
    assert!(said.contains("Task con chưa được tạo"), "{said}");
    bench.wait_for(cx, "field-4");
    assert_eq!(bench.label(cx, "field-4"), "Backend", "as its sibling has");
    bench.click_ready(cx, "history-retry-failed");
    bench.until(cx, "written", |b, cx| !b.has(cx, "history-retry-failed"));
    assert_eq!(issues.created()[0]["custom_fields"][0]["value"], "Backend");
    assert_eq!(ledger.entries().len(), 1);
}
