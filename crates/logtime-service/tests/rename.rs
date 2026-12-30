//! Needs the Docker Redmine: scripts/redmine-test.sh
#![cfg(feature = "redmine-it")]

mod support;

use chrono::{Days, NaiveDate};
use logtime_config::{Credentials, MemoryVault, Paths};
use logtime_engine::model::{IssueRename, OpPayload, OpStatus, PlanItem, Target, WritePlan};
use logtime_service::Service;
use redmine_client::{ClientOptions, RedmineClient};

#[tokio::test]
async fn a_rename_changes_only_the_name() {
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
    let client = RedmineClient::new(
        support::REDMINE_URL,
        &support::api_key(),
        ClientOptions::default(),
    )
    .unwrap();

    // A sub-task of this run alone, with an hour on it.
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos() as u64;
    let found = client.search_issues("Quản lý công nợ", 5).await.unwrap();
    let parent = found.first().expect("seeded by docker/seed.rb");
    let day = NaiveDate::from_ymd_opt(2023, 1, 1)
        .unwrap()
        .checked_add_days(Days::new(stamp / 1000 % 360))
        .unwrap();
    let subtask = logtime_engine::model::SubtaskDraft {
        key: format!("rename-{stamp}"),
        parent_id: parent.id,
        parent_subject: parent.subject.clone(),
        project_id: parent.project.id,
        project_name: parent.project.name.clone(),
        tracker_id: parent.tracker.id,
        subject: format!("Tên cũ {stamp}"),
        start_date: None,
        custom_fields: Vec::new(),
    };
    let item = PlanItem {
        id: "a".into(),
        date: day,
        target: Target::NewSubtask {
            key: subtask.key.clone(),
        },
        hours: 0.5,
        activity_id: None,
        comments: format!("rename test {stamp}"),
        kind: Default::default(),
    };
    let plan = WritePlan {
        subtasks: vec![subtask],
        items: vec![item],
        ..Default::default()
    };
    let batch = service.write_plan(plan, "ghi", &mut |_| {}).await.unwrap();
    let issue = batch.ops[0].result_id.expect("created");
    let logged = |entries: Vec<redmine_client::TimeEntry>| {
        let mine = entries
            .into_iter()
            .find(|e| e.issue.as_ref().map(|i| i.id) == Some(issue));
        let entry = mine.expect("the entry");
        (entry.id, entry.hours, entry.comments)
    };
    let before = logged(client.my_time_entries(day, day).await.unwrap());

    let after = format!("Tên mới {stamp}");
    let plan = WritePlan {
        renames: vec![IssueRename {
            issue_id: issue,
            // What the page showed may be old; Redmine's own name is kept.
            before: "tên trên màn hình".into(),
            after: after.clone(),
        }],
        ..Default::default()
    };
    let label = logtime_service::words::batch_label(&plan);
    service.write_plan(plan, &label, &mut |_| {}).await.unwrap();

    assert_eq!(service.issue(issue).await.unwrap().subject, after);
    assert_eq!(
        logged(client.my_time_entries(day, day).await.unwrap()),
        before,
        "hours and comment stay"
    );
    let history = service.batches(50).unwrap();
    assert_eq!(history[0].label, format!("Đổi tên #{issue}"));
    assert_eq!(history[0].ops[0].status, OpStatus::Done);
    let OpPayload::RenameIssue(rename) = &history[0].ops[0].payload else {
        panic!("a rename")
    };
    assert_eq!(rename.before, format!("Tên cũ {stamp}"));
}
