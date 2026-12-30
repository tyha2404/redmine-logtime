//! Leave goes where HR keeps it: a new issue under the month's parent, with the hours on it.

use chrono::NaiveDate;
use logtime_config::{Credentials, MemoryVault, Paths};
use logtime_core::leave::Span;
use logtime_engine::model::OpStatus;
use logtime_service::Service;
use serde_json::{Value, json};
use wiremock::matchers::{body_partial_json, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

const KEY: &str = "0123456789abcdef0123456789abcdef01234567";

fn day(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

fn named(id: u32, name: &str) -> Value {
    json!({"id": id, "name": name})
}

async fn answer(server: &MockServer, route: &str, body: Value) {
    Mock::given(method("GET"))
        .and(path(route))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(server)
        .await;
}

fn issue(id: u32, subject: &str, parent: Option<u32>) -> Value {
    json!({"id": id, "subject": subject, "project": named(108, "Annual Leave"), "tracker": named(7, "Leave"),
           "status": named(1, "New"), "author": named(1, "HR"), "parent": parent.map(|p| json!({"id": p}))})
}

fn entry(id: u32, project: u32, on: NaiveDate) -> Value {
    json!({"id": id, "project": named(project, "Annual Leave"), "issue": {"id": 700}, "user": named(5, "Dev A"),
           "activity": named(11, "Annual Leave"), "hours": 8.0, "comments": "", "spent_on": on})
}

#[tokio::test]
async fn leave_goes_under_the_month_parent() {
    let server = MockServer::start().await;
    let user = json!({"user": {"id": 5, "login": "dev1", "firstname": "Dev", "lastname": "A"}});
    answer(&server, "/users/current.json", user).await;
    let projects = [
        named(1, "Dự án thử"),
        named(108, "Annual Leave"),
        named(109, "Sick Leave"),
    ];
    let projects = json!({"projects": projects, "total_count": 3});
    answer(&server, "/projects.json", projects).await;
    let activities = json!([
        named(9, "Development"),
        named(11, "Annual Leave"),
        named(12, "Nghỉ ốm")
    ]);
    answer(
        &server,
        "/enumerations/time_entry_activities.json",
        json!({ "time_entry_activities": activities }),
    )
    .await;
    // Last year's parent, this month's, and the user's own past leave.
    let parents = [
        issue(80, "Xin nghỉ phép Tháng 10.2025", None),
        issue(81, "Xin nghỉ phép Tháng 10.2026", None),
        issue(82, "BE - Tên xin nghỉ phép ngày 02/03/2026", Some(70)),
    ];
    let parents = json!({"issues": parents, "total_count": 3});
    answer(&server, "/issues.json", parents).await;
    let project = |id: &str| {
        let filter = query_param("project_id", id);
        Mock::given(method("GET"))
            .and(path("/time_entries.json"))
            .and(filter)
    };
    // A sub-project's entries come with the filter: they are another kind's.
    let annual = [
        entry(2, 108, day(2026, 5, 4)),
        entry(3, 120, day(2026, 5, 5)),
    ];
    let annual = json!({"time_entries": annual, "total_count": 2});
    project("108")
        .respond_with(ResponseTemplate::new(200).set_body_json(annual))
        .mount(&server)
        .await;
    let sick = json!({"time_entries": [entry(1, 109, day(2026, 3, 2))], "total_count": 1});
    project("109")
        .respond_with(ResponseTemplate::new(200).set_body_json(sick))
        .mount(&server)
        .await;
    let none = json!({"time_entries": [], "total_count": 0});
    answer(&server, "/time_entries.json", none).await;

    let dir = tempfile::tempdir().unwrap();
    let vault = Credentials::with_vault(MemoryVault::default());
    let service = Service::with_credentials(Paths::under(dir.path()), vault).unwrap();
    service.connect(&server.uri(), KEY, false).await.unwrap();

    let found = service.discover_leave().await.unwrap();
    assert_eq!(found.name.as_deref(), Some("BE - Tên"));
    let kinds: Vec<_> = found
        .types
        .iter()
        .map(|t| (t.key.as_str(), t.project_id, t.activity_id, t.days_per_year))
        .collect();
    assert_eq!(
        kinds,
        [
            ("annual", 108, Some(11), Some(12.0)),
            ("sick", 109, Some(12), Some(4.0))
        ]
    );
    let mut settings = service.settings();
    settings.leave_types = found.types;
    settings.leave_name = "BE - Tên".into();
    service.save_settings(settings).unwrap();

    let year = service.leave_entries(2026).await.unwrap();
    assert_eq!(year.iter().map(|e| e.id).collect::<Vec<_>>(), [1, 2]);

    let missing = service.leave_parent(108, day(2026, 11, 2)).await;
    assert!(missing.unwrap_err().message.contains("tháng 11/2026"));

    // Exactly these two calls, and nothing before them.
    let made =
        json!({"issue": issue(900, "BE - Tên xin nghỉ phép sáng ngày 29/10/2026", Some(81))});
    let asked = json!({"issue": {"parent_issue_id": 81, "project_id": 108, "tracker_id": 7,
        "subject": "BE - Tên xin nghỉ phép sáng ngày 29/10/2026", "start_date": "2026-10-29"}});
    Mock::given(method("POST"))
        .and(path("/issues.json"))
        .and(body_partial_json(asked))
        .respond_with(ResponseTemplate::new(201).set_body_json(made))
        .expect(1)
        .mount(&server)
        .await;
    let asked = json!({"time_entry": {"issue_id": 900, "hours": 4.0, "activity_id": 11,
        "spent_on": "2026-10-29", "comments": "Nghỉ phép năm nửa ngày"}});
    let mut logged = entry(901, 108, day(2026, 10, 29));
    logged["hours"] = json!(4.0);
    Mock::given(method("POST"))
        .and(path("/time_entries.json"))
        .and(body_partial_json(asked))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({ "time_entry": logged })))
        .expect(1)
        .mount(&server)
        .await;
    let plan = service
        .leave_plan("annual", day(2026, 10, 29), Span::Morning, "")
        .await
        .unwrap();
    assert_eq!(
        plan.subtasks[0].subject,
        "BE - Tên xin nghỉ phép sáng ngày 29/10/2026"
    );
    let batch = service.write_plan(plan, "nghỉ", &mut |_| {}).await.unwrap();
    assert!(
        batch.ops.iter().all(|o| o.status == OpStatus::Done),
        "{batch:?}"
    );

    // The user's own words for the issue.
    let plan = service
        .leave_plan("annual", day(2026, 10, 30), Span::Full, " Nghỉ cưới ")
        .await
        .unwrap();
    assert_eq!(plan.subtasks[0].subject, "Nghỉ cưới");
    assert_eq!(plan.items[0].hours, 8.0);
}
