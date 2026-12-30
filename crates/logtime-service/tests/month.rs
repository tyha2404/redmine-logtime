//! Needs the Docker Redmine: scripts/redmine-test.sh
#![cfg(feature = "redmine-it")]

mod support;

use chrono::NaiveDate;
use logtime_config::{Credentials, MemoryVault, Paths};
use logtime_service::Service;

/// Reads the October 2026 entries the seed script writes.
#[tokio::test]
async fn entries_carry_their_tasks() {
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

    let month = service.month(2026, 10).await.unwrap();

    assert_eq!(month.days.len(), 31);
    let day = |d: u32| {
        month
            .days
            .iter()
            .find(|x| x.date == NaiveDate::from_ymd_opt(2026, 10, d).unwrap())
            .unwrap()
    };
    assert_eq!(day(26).hours, 8.0);
    // The project's name depends on when the database was first seeded.
    assert!(day(26).entries.iter().all(|e| !e.project.name.is_empty()));
    let mut logged: Vec<(&str, &str, f64)> = day(26)
        .entries
        .iter()
        .map(|e| {
            let issue = e.issue.as_ref().unwrap();
            let parent = issue
                .parent
                .as_ref()
                .and_then(|p| p.subject.as_deref())
                .unwrap_or("");
            (parent, issue.subject.as_deref().unwrap_or(""), e.hours)
        })
        .collect();
    logged.sort_by(|a, b| a.1.cmp(b.1));
    assert_eq!(
        logged,
        [
            ("Module Sự kiện", "Review Module Sự kiện", 3.0),
            (
                "Quản lý công nợ khách hàng",
                "[FE] Màn hình danh sách công nợ",
                5.0
            ),
        ]
    );
}
