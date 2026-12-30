//! What the user logged before: the parents offered first, and those that went away.

use chrono::Local;
use logtime_config::{Credentials, MemoryVault, Paths};
use logtime_core::Settings;
use logtime_service::{Learned, Service};
use serde_json::{Value, json};
use wiremock::matchers::{path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn issue(id: u32, parent: Option<u32>) -> Value {
    let named = |id: u32, name: &str| json!({"id": id, "name": name});
    json!({"id": id, "subject": format!("Task {id}"), "project": named(1, "ABC"), "tracker": named(2, "Task"),
           "status": named(1, "New"), "author": named(1, "BA"), "parent": parent.map(|p| json!({"id": p}))})
}

fn ok(body: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(body)
}

async fn redmine(entries: Value) -> (MockServer, tempfile::TempDir, Service) {
    let server = MockServer::start().await;
    let count = entries.as_array().unwrap().len();
    Mock::given(path("/time_entries.json"))
        .respond_with(ok(json!({"time_entries": entries, "total_count": count})))
        .mount(&server)
        .await;
    let dir = tempfile::tempdir().unwrap();
    let vault = Credentials::with_vault(MemoryVault::default());
    let service = Service::with_credentials(Paths::under(dir.path()), vault).unwrap();
    let settings = Settings {
        redmine_url: server.uri(),
        workdays: vec![1, 2, 3, 4, 5, 6, 7],
        ..Settings::default()
    };
    service.save_settings(settings).unwrap();
    service.save_api_key("0123456789abcdef").unwrap();
    (server, dir, service)
}

#[tokio::test]
async fn parents_come_in_the_order_they_were_logged_on() {
    let today = Local::now().date_naive();
    let entry = |id: u32, days: u64, issue: u32| {
        json!({"id": id, "project": {"id": 1, "name": "ABC"}, "issue": {"id": issue}, "user": {"id": 5, "name": "A"},
               "activity": {"id": 9, "name": "Dev"}, "hours": 1.0, "comments": "",
               "spent_on": today - chrono::Days::new(days)})
    };
    let (server, _dir, service) = redmine(json!([entry(1, 3, 11), entry(2, 1, 12)])).await;
    // Redmine answers by number, whatever the order asked for.
    let answers = [
        ("*", json!([issue(11, Some(21)), issue(12, Some(22))])),
        ("open", json!([issue(21, None), issue(22, None)])),
    ];
    for (status, issues) in answers {
        Mock::given(path("/issues.json"))
            .and(query_param("status_id", status))
            .respond_with(ok(json!({"issues": issues, "total_count": 2})))
            .mount(&server)
            .await;
    }
    let parents = service.recent_parents().await.unwrap();
    let ids: Vec<_> = parents.iter().map(|p| p.id).collect();
    assert_eq!(ids, [22, 21], "the one logged on last comes first");
}

#[tokio::test]
async fn a_parent_that_cannot_be_read_is_said() {
    // Nothing answers for issue #42.
    let (_server, _dir, service) = redmine(json!([])).await;
    let learned = Learned {
        text: "Sửa công nợ".into(),
        parent_id: 42,
        parent_subject: "Quản lý công nợ".into(),
        subtask_id: None,
        subtask_subject: "Sửa công nợ".into(),
        project_hint: String::new(),
        comment: String::new(),
    };
    service.remember_tasks(vec![learned]).unwrap();
    let today = Local::now().date_naive();
    let view = service
        .quick_report("Sửa công nợ".into(), Some(today))
        .await
        .unwrap();
    assert!(view.tasks[0].parent.is_none());
    let said = view.tasks[0].problems.join(" ");
    assert!(said.contains("Không đọc được task cha #42"), "{said}");
}
