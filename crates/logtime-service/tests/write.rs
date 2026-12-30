//! Needs the Docker Redmine: scripts/redmine-test.sh
#![cfg(feature = "redmine-it")]

mod support;

use std::collections::HashMap;

use chrono::{Days, NaiveDate};
use logtime_config::{Credentials, MemoryVault, Paths};
use logtime_engine::model::{OpPayload, OpStatus, PlanItem, SubtaskDraft, Target, WritePlan};
use logtime_service::Service;
use redmine_client::{ClientOptions, RedmineClient};

/// A day of 2024 nothing else uses, different on every run: the database outlives the tests.
fn free_day(slot: u64) -> NaiveDate {
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .subsec_nanos() as u64;
    NaiveDate::from_ymd_opt(2024, 1, 1)
        .unwrap()
        .checked_add_days(Days::new((seed / 7 + slot * 97) % 360))
        .unwrap()
}

fn client() -> RedmineClient {
    RedmineClient::new(
        support::REDMINE_URL,
        &support::api_key(),
        ClientOptions::default(),
    )
    .unwrap()
}

async fn hours_on(day: NaiveDate) -> f64 {
    let entries = client().my_time_entries(day, day).await.unwrap();
    entries.iter().map(|e| e.hours).sum()
}

fn item(id: &str, day: NaiveDate, target: Target, hours: f64) -> PlanItem {
    PlanItem {
        id: id.into(),
        date: day,
        target,
        hours,
        activity_id: None,
        comments: format!("write test {id}"),
        kind: Default::default(),
    }
}

#[tokio::test]
async fn retry_sends_only_what_failed() {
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

    // The seeded parent task of the [FE] sub-task.
    let found = client().search_issues("Quản lý công nợ", 5).await.unwrap();
    let parent = found.first().expect("seeded by docker/seed.rb");
    let day = free_day(0);
    let before = hours_on(day).await;

    let subtask = |subject: String| SubtaskDraft {
        key: format!("write-test-{day}-{}", before),
        parent_id: parent.id,
        parent_subject: parent.subject.clone(),
        project_id: parent.project.id,
        project_name: parent.project.name.clone(),
        tracker_id: found[0].tracker.id,
        subject,
        start_date: None,
        custom_fields: Vec::new(),
    };
    let key = subtask(String::new()).key;
    let on_issue = Target::Issue {
        issue_id: parent.id,
        label: parent.subject.clone(),
    };
    let plan = WritePlan {
        // A subject over 255 characters: Redmine refuses the sub-task, so its entry cannot be written.
        subtasks: vec![subtask("x".repeat(300))],
        items: vec![
            item("a", day, on_issue.clone(), 0.5),
            item("b", day, Target::NewSubtask { key: key.clone() }, 0.5),
        ],
        ..Default::default()
    };

    let mut seen = Vec::new();
    let batch = service
        .write_plan(plan, "test", &mut |op| seen.push(op.status))
        .await
        .unwrap();
    let count = |b: &logtime_engine::model::Batch, s: OpStatus| {
        b.ops.iter().filter(|o| o.status == s).count()
    };
    assert_eq!(
        (
            count(&batch, OpStatus::Done),
            count(&batch, OpStatus::Failed)
        ),
        (1, 2)
    );
    assert_eq!(
        seen.len(),
        batch.ops.len(),
        "each op is reported as it ends"
    );
    assert_eq!(hours_on(day).await, before + 0.5);

    // Retrying sends the failed ones again, and never the one that is done.
    let again = service
        .retry_batch(batch.id, HashMap::new(), &mut |_| {})
        .await
        .unwrap();
    assert_eq!(count(&again, OpStatus::Done), 1);
    assert_eq!(hours_on(day).await, before + 0.5);
    assert_eq!(service.batches(50).unwrap().len(), 1);

    // The hours Redmine holds now count towards the daily limit.
    let too_much = WritePlan {
        items: vec![item("c", day, on_issue, 24.0)],
        ..Default::default()
    };
    let refused = service
        .write_plan(too_much, "test", &mut |_| {})
        .await
        .unwrap_err();
    assert!(refused.message.contains("vượt 24h"), "{refused:?}");
    assert_eq!(
        service.batches(50).unwrap().len(),
        1,
        "nothing was recorded"
    );
}

async fn connected(dir: &std::path::Path) -> Service {
    let service = Service::with_credentials(
        Paths::under(dir),
        Credentials::with_vault(MemoryVault::default()),
    )
    .unwrap();
    service
        .connect(support::REDMINE_URL, &support::api_key(), false)
        .await
        .unwrap();
    service
}

#[tokio::test]
async fn resume_writes_the_rest() {
    let dir = tempfile::tempdir().unwrap();
    let found = client().search_issues("Quản lý công nợ", 5).await.unwrap();
    let parent = found.first().expect("seeded by docker/seed.rb");
    let day = free_day(1);
    let before = hours_on(day).await;
    let target = Target::Issue {
        issue_id: parent.id,
        label: parent.subject.clone(),
    };
    let ops: Vec<_> = ["a", "b", "c"]
        .iter()
        .map(|id| OpPayload::CreateTimeEntry(item(id, day, target.clone(), 0.5)))
        .collect();

    // The app was cut off after the first: one done, one sent without an answer, one untouched.
    let service = connected(dir.path()).await;
    let store = service.store().unwrap();
    let id = store
        .create_batch("cut", support::REDMINE_URL, &ops)
        .unwrap();
    let cut = store.batch(id).unwrap();
    let me = client().current_user().await.unwrap();
    let activity = client().time_entry_activities().await.unwrap()[0].id;
    for n in [0, 1] {
        let entry = redmine_client::NewTimeEntry {
            issue_id: parent.id,
            spent_on: day,
            hours: 0.5,
            activity_id: Some(activity),
            comments: format!("write test {}", ["a", "b"][n]),
        };
        let made = client().create_time_entry(&entry).await.unwrap();
        assert_eq!(made.user.id, me.id);
        let (status, result) = match n {
            0 => (OpStatus::Done, Some(made.id)),
            _ => (OpStatus::Running, None),
        };
        store.set_op(cut.ops[n].id, status, result, None).unwrap();
    }
    drop(service);

    let service = connected(dir.path()).await;
    let batch = service.resume_batch(id, &mut |_| {}).await.unwrap();
    assert!(
        batch.ops.iter().all(|o| o.status == OpStatus::Done),
        "{batch:?}"
    );
    assert_eq!(hours_on(day).await, before + 1.5, "each written once");
}
