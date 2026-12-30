//! Looking issues up for the pickers.

use std::time::{Duration, Instant};

use chrono::{Days, Local};
use logtime_engine::fields;
use redmine_client::{Activity, Issue, TimeEntry, Tracker};

use crate::{Failure, FieldRequest, IssueBrief, Service, SubtaskFields};

/// How far back the parents last logged on are looked for.
const RECENT_DAYS: u64 = 90;
/// They are read again after this long.
const RECENT_KEPT: Duration = Duration::from_secs(5 * 60);

/// Issues the entries were logged on, latest first, each once.
fn recent_issue_ids(entries: &[TimeEntry]) -> Vec<u32> {
    let mut sorted: Vec<&TimeEntry> = entries.iter().collect();
    sorted.sort_by_key(|e| std::cmp::Reverse(e.spent_on));
    let mut ids = Vec::new();
    for id in sorted.iter().filter_map(|e| e.issue.as_ref().map(|i| i.id)) {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    ids
}

/// Parents of `issues`, in the order of `logged`, each once.
fn parents_in_order(logged: &[u32], issues: &[Issue]) -> Vec<u32> {
    let mut parents = Vec::new();
    for id in logged {
        let issue = issues.iter().find(|i| i.id == *id);
        if let Some(parent) = issue.and_then(|i| i.parent.as_ref())
            && !parents.contains(&parent.id)
        {
            parents.push(parent.id);
        }
    }
    parents
}

fn briefs(issues: Vec<Issue>) -> Vec<IssueBrief> {
    issues.into_iter().map(Into::into).collect()
}

impl Service {
    /// `#123` or `123` finds that issue, any other text searches open issues by subject.
    pub async fn search_issues(&self, query: &str) -> Result<Vec<IssueBrief>, Failure> {
        let q = query.trim();
        if q.is_empty() {
            return Ok(Vec::new());
        }
        let client = self.redmine()?;
        if let Ok(id) = q.trim_start_matches('#').parse::<u32>() {
            return match client.issue(id).await {
                Ok(issue) => Ok(vec![issue.into()]),
                Err(redmine_client::Error::NotFound(_)) => Ok(Vec::new()),
                Err(e) => Err(e.into()),
            };
        }
        Ok(briefs(client.search_issues(q, 20).await?))
    }

    pub async fn issue(&self, id: u32) -> Result<IssueBrief, Failure> {
        match self.redmine()?.issue(id).await {
            Ok(issue) => Ok(issue.into()),
            Err(redmine_client::Error::NotFound(_)) => Err(Failure::new(
                "not_found",
                format!("Không tìm thấy issue #{id} hoặc bạn không có quyền xem."),
            )),
            Err(e) => Err(e.into()),
        }
    }

    /// Open parents of the issues the user logged on lately, the most recent first: what a parent
    /// picker opens with.
    pub async fn recent_parents(&self) -> Result<Vec<IssueBrief>, Failure> {
        let url = self.settings().redmine_url;
        if let Some((from, at, list)) = &*self.recent_parents.lock().unwrap()
            && *from == url
            && at.elapsed() < RECENT_KEPT
        {
            return Ok(list.clone());
        }
        let client = self.redmine()?;
        let today = Local::now().date_naive();
        let from = today
            .checked_sub_days(Days::new(RECENT_DAYS))
            .unwrap_or(today);
        let logged = recent_issue_ids(&client.my_time_entries(from, today).await?);
        let issues = client.issues_by_ids(&logged).await?;
        let parents = parents_in_order(&logged, &issues);
        let mut found = client.open_issues_by_ids(&parents).await?;
        found.sort_by_key(|i| parents.iter().position(|&p| p == i.id));
        let list = briefs(found);
        *self.recent_parents.lock().unwrap() = Some((url, Instant::now(), list.clone()));
        Ok(list)
    }

    /// The user's sub-tasks of `parent`, to log on one that exists.
    pub async fn children(&self, parent: u32) -> Result<Vec<IssueBrief>, Failure> {
        Ok(briefs(self.redmine()?.my_children(parent).await?))
    }

    pub async fn trackers(&self) -> Result<Vec<Tracker>, Failure> {
        Ok(self.redmine()?.trackers().await?)
    }

    /// Every activity in use, those of leave included.
    pub async fn activities(&self) -> Result<Vec<Activity>, Failure> {
        let mut all = self.redmine()?.time_entry_activities().await?;
        all.retain(|a| a.active);
        Ok(all)
    }

    /// Activities that fit work: the ones kept for leave are left out.
    pub async fn work_activities(&self) -> Result<Vec<Activity>, Failure> {
        let settings = self.settings();
        let mut all = self.activities().await?;
        all.retain(|a| {
            Some(a.id) == settings.default_activity_id
                || !settings
                    .leave_types
                    .iter()
                    .any(|t| t.activity_id == Some(a.id))
        });
        Ok(all)
    }

    /// Custom fields the new sub-tasks need, with values to choose from.
    pub async fn subtask_fields(
        &self,
        requests: Vec<FieldRequest>,
    ) -> Result<Vec<SubtaskFields>, Failure> {
        let url = self.settings().redmine_url;
        let client = self.redmine()?;
        Ok(fields::subtask_fields(self.store()?, &client, &url, &requests).await?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn entry(issue: u32, spent_on: &str) -> TimeEntry {
        serde_json::from_value(json!({
            "id": 1, "project": {"id": 1, "name": "ABC"}, "issue": {"id": issue},
            "user": {"id": 7, "name": "Dev"}, "activity": {"id": 9, "name": "Dev"},
            "hours": 1.0, "spent_on": spent_on
        }))
        .unwrap()
    }

    fn issue(id: u32, parent: Option<u32>) -> Issue {
        serde_json::from_value(json!({
            "id": id, "subject": "x", "project": {"id": 1, "name": "ABC"},
            "tracker": {"id": 2, "name": "Task"}, "status": {"id": 1, "name": "New"},
            "author": {"id": 7, "name": "Dev"},
            "parent": parent.map(|p| json!({"id": p}))
        }))
        .unwrap()
    }

    #[test]
    fn recent_parents_follow_the_latest_entry() {
        let entries = [
            entry(10, "2026-10-01"),
            entry(20, "2026-10-20"),
            entry(11, "2026-10-15"),
            entry(10, "2026-10-02"),
        ];
        let logged = recent_issue_ids(&entries);
        assert_eq!(logged, vec![20, 11, 10]);
        // 20 and 10 share parent 2; 11 has none.
        let issues = [issue(10, Some(2)), issue(11, None), issue(20, Some(2))];
        assert_eq!(parents_in_order(&logged, &issues), vec![2]);
        let issues = [issue(10, Some(3)), issue(11, Some(1)), issue(20, Some(2))];
        assert_eq!(parents_in_order(&logged, &issues), vec![2, 1, 3]);
    }
}
