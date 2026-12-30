//! The month on the calendar.

use std::collections::HashMap;

use chrono::{Local, NaiveDate};
use logtime_core::calendar::{self, MonthSummary};
use logtime_core::reminder::week_start;
use redmine_client::{IdRef, Issue, RedmineClient, TimeEntry};

use crate::{Failure, Service};

impl Service {
    /// The hours logged from Monday to `today`, leave included.
    pub async fn week_hours(&self, today: NaiveDate) -> Result<Vec<(NaiveDate, f64)>, Failure> {
        let entries = self
            .redmine()?
            .my_time_entries(week_start(today), today)
            .await?;
        Ok(entries.into_iter().map(|e| (e.spent_on, e.hours)).collect())
    }

    /// The user's time of a month, each entry with its task and the task above it.
    pub async fn month(&self, year: i32, month: u32) -> Result<MonthSummary, Failure> {
        let invalid = || Failure::new("invalid_month", "Tháng không hợp lệ.");
        let settings = self.settings();
        let (from, to) = calendar::month_range(year, month).ok_or_else(invalid)?;
        let client = self.client(None, None, settings.accept_invalid_certs)?;
        let mut entries = client.my_time_entries(from, to).await?;
        add_issue_subjects(&client, &mut entries).await;
        calendar::summarize_month(year, month, entries, &settings, Local::now().date_naive())
            .ok_or_else(invalid)
    }
}

/// Time entries carry only the issue id; look up each issue's subject and parent task (one request
/// per 100 issues, plus one for the parents). Best effort: the month still shows if a lookup fails.
async fn add_issue_subjects(client: &RedmineClient, entries: &mut [TimeEntry]) {
    let mut ids: Vec<u32> = entries
        .iter()
        .filter_map(|e| e.issue.as_ref().map(|i| i.id))
        .collect();
    ids.sort_unstable();
    ids.dedup();
    if ids.is_empty() {
        return;
    }
    let mut issues: HashMap<u32, Issue> = match client.issues_by_ids(&ids).await {
        Ok(found) => found.into_iter().map(|i| (i.id, i)).collect(),
        Err(e) => {
            tracing::warn!("issue subjects for the month: {e}");
            return;
        }
    };
    let mut parents: Vec<u32> = issues
        .values()
        .filter_map(|i| i.parent.as_ref().map(|p| p.id))
        .filter(|id| !issues.contains_key(id))
        .collect();
    parents.sort_unstable();
    parents.dedup();
    if !parents.is_empty() {
        match client.issues_by_ids(&parents).await {
            Ok(found) => issues.extend(found.into_iter().map(|i| (i.id, i))),
            Err(e) => tracing::warn!("parent tasks for the month: {e}"),
        }
    }
    for issue in entries.iter_mut().filter_map(|e| e.issue.as_mut()) {
        let Some(found) = issues.get(&issue.id) else {
            continue;
        };
        issue.subject = Some(found.subject.clone());
        issue.parent = found.parent.as_ref().map(|p| {
            Box::new(IdRef {
                id: p.id,
                subject: issues.get(&p.id).map(|i| i.subject.clone()),
                parent: None,
            })
        });
    }
}
