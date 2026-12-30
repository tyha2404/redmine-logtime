//! Needs the Docker Redmine: scripts/redmine-test.sh
#![cfg(feature = "redmine-it")]

mod support;

use std::collections::HashMap;

use logtime_config::{Credentials, MemoryVault, Paths};
use logtime_engine::model::{OpPayload, OpStatus, PlanItem, SubtaskDraft, Target, WritePlan};
use logtime_service::{FieldRequest, Service};
use redmine_client::CustomField;

#[tokio::test]
async fn required_fields_are_found() {
    let dir = tempfile::tempdir().unwrap();
    let service = Service::with_credentials(
        Paths::under(dir.path()),
        Credentials::with_vault(MemoryVault::default()),
    )
    .unwrap();
    service
        .connect(support::REDMINE_URL, &support::api_key(), false)
        .await
        .unwrap();

    // By name, then by number.
    let found = service.search_issues("Sàn thương mại").await.unwrap();
    let parent = found.first().expect("seeded by docker/seed.rb").clone();
    let by_number = service.search_issues(&format!("#{}", parent.id)).await;
    assert_eq!(by_number.unwrap()[0].id, parent.id);
    assert_eq!(service.issue(parent.id).await.unwrap().id, parent.id);
    let gone = service.issue(99_999_999).await.unwrap_err();
    assert!(gone.message.contains("#99999999"), "{gone:?}");
    assert!(
        service
            .activities()
            .await
            .unwrap()
            .iter()
            .any(|a| a.name == "Development")
    );

    let trackers = service.trackers().await.unwrap();
    let tracker = trackers.iter().find(|t| t.name == "Task").unwrap();
    let day = chrono::NaiveDate::from_ymd_opt(2023, 3, 1).unwrap();
    let subject = format!("Task con thử {}", std::process::id());
    let subtask = SubtaskDraft {
        key: format!("fields-{}", std::process::id()),
        parent_id: parent.id,
        parent_subject: parent.subject.clone(),
        project_id: parent.project_id,
        project_name: parent.project_name.clone(),
        tracker_id: tracker.id,
        subject: subject.clone(),
        start_date: None,
        custom_fields: Vec::new(),
    };
    let plan = WritePlan {
        subtasks: vec![subtask.clone()],
        items: vec![PlanItem {
            id: "a".into(),
            date: day,
            target: Target::NewSubtask {
                key: subtask.key.clone(),
            },
            hours: 0.25,
            activity_id: None,
            comments: subject.clone(),
            kind: Default::default(),
        }],
        ..Default::default()
    };
    let refused = service.write_plan(plan, "test", &mut |_| {}).await.unwrap();
    let failed = refused
        .ops
        .iter()
        .find(|o| o.status == OpStatus::Failed)
        .unwrap();
    assert!(matches!(failed.payload, OpPayload::CreateSubtask(_)));

    // What Redmine asked for, with the values used on similar issues.
    let request = FieldRequest {
        subtask: subtask.clone(),
        error: failed.error.clone(),
    };
    let rows = service.subtask_fields(vec![request]).await.unwrap();
    let field = &rows[0].fields[0];
    assert_eq!(field.name, "Epic type");
    assert!(
        field.options.iter().any(|o| o.value == "Backend"),
        "{field:?}"
    );

    let value = CustomField {
        id: field.id,
        name: field.name.clone(),
        value: "Backend".into(),
    };
    let values = HashMap::from([(subtask.key.clone(), vec![value])]);
    let batch = service
        .retry_batch(refused.id, values, &mut |_| {})
        .await
        .unwrap();
    assert!(
        batch.ops.iter().all(|o| o.status == OpStatus::Done),
        "{:?}",
        batch.ops
    );
    let children = service.children(parent.id).await.unwrap();
    assert!(children.iter().any(|c| c.subject == subject));
}
