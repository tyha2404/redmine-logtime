//! Report text → tasks checked against Redmine, with each day's free hours.

use std::collections::BTreeMap;

use ai_bridge::memory;
use ai_bridge::report::{self, DayCapacity, Duplicate, KnownWork, ReportAnalysis, ReportTask};
use chrono::NaiveDate;
use logtime_core::Settings;
use logtime_core::recurring::{self, FixedEntry};
use redmine_client::{Issue, TimeEntry};
use serde::{Deserialize, Serialize};

use crate::Failure;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct IssueBrief {
    pub id: u32,
    pub subject: String,
    pub project_id: u32,
    pub project_name: String,
    pub tracker: String,
    pub status: String,
    pub parent_id: Option<u32>,
}

impl From<Issue> for IssueBrief {
    fn from(i: Issue) -> Self {
        Self {
            id: i.id,
            subject: i.subject,
            project_id: i.project.id,
            project_name: i.project.name,
            tracker: i.tracker.name,
            status: i.status.name,
            parent_id: i.parent.map(|p| p.id),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TaskView {
    pub task: ReportTask,
    pub parent: Option<IssueBrief>,
    pub existing_subtask: Option<IssueBrief>,
    pub problems: Vec<String>,
    /// Days dropped because this work is already logged.
    #[serde(default)]
    pub duplicates: Vec<Duplicate>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ReportView {
    pub analysis: ReportAnalysis,
    pub tasks: Vec<TaskView>,
    pub days: Vec<DayCapacity>,
    /// Dates after today that were left out of the plan.
    pub skipped_future: Vec<NaiveDate>,
    /// The calendar day this report is for, when reported per day.
    #[serde(default)]
    pub day: Option<NaiveDate>,
    /// Recurring work due on the reported days, logged before the split.
    #[serde(default)]
    pub recurring: Vec<FixedEntry>,
    /// Workdays without a report: left empty and pointed out to the user.
    #[serde(default)]
    pub missing: Vec<NaiveDate>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct LastReport {
    pub text: String,
    #[serde(default)]
    pub day: Option<NaiveDate>,
    pub view: Option<ReportView>,
}

/// Active activities usable for work (not the ones reserved for leave), best effort.
pub(super) async fn work_activities(
    client: &redmine_client::RedmineClient,
    settings: &Settings,
) -> Vec<(u32, String)> {
    let all = client.time_entry_activities().await.unwrap_or_default();
    let leave: Vec<u32> = settings
        .leave_types
        .iter()
        .filter_map(|t| t.activity_id)
        .collect();
    all.into_iter()
        .filter(|a| {
            a.active && (!leave.contains(&a.id) || Some(a.id) == settings.default_activity_id)
        })
        .map(|a| (a.id, a.name))
        .collect()
}

/// Keeps what an agent's analysis may say about which days had work.
pub(super) fn settle_dates(
    analysis: &mut ReportAnalysis,
    today: NaiveDate,
    day: Option<NaiveDate>,
) {
    if let Some(d) = day {
        analysis.pin_to_day(d);
    } else {
        analysis.keep_reported_days(today);
    }
    // Only a quick match leaves work out; an agent plans the whole day.
    analysis.unmatched.clear();
    analysis.unwritten_leave.clear();
}

/// The last day to plan. One picked on the calendar is planned even if it is in the future.
fn last_day(analysis: &ReportAnalysis, today: NaiveDate, day: Option<NaiveDate>) -> NaiveDate {
    match day {
        Some(_) => analysis.period_to,
        None => analysis.period_to.min(today),
    }
}

/// The user's time entries on the days to plan.
pub(super) async fn logged(
    client: &redmine_client::RedmineClient,
    analysis: &ReportAnalysis,
    today: NaiveDate,
    day: Option<NaiveDate>,
) -> Result<Vec<TimeEntry>, Failure> {
    let (from, last) = (analysis.period_from, last_day(analysis, today, day));
    if from > last {
        return Ok(Vec::new());
    }
    Ok(client.my_time_entries(from, last).await?)
}

/// Checks an analysis against Redmine: drops work already logged, verifies
/// the issues, and works out each day's free hours.
pub(super) async fn build_view(
    client: &redmine_client::RedmineClient,
    settings: &Settings,
    mut analysis: ReportAnalysis,
    today: NaiveDate,
    day: Option<NaiveDate>,
) -> Result<ReportView, Failure> {
    let existing = logged(client, &analysis, today, day).await?;
    let mut duplicates = drop_logged(&mut analysis, &existing, settings);
    let mut tasks = Vec::new();
    for task in &analysis.tasks {
        let mut view = verify_task(client, task.clone()).await;
        view.duplicates = duplicates.remove(&task.key).unwrap_or_default();
        tasks.push(view);
    }
    let mut view = ReportView {
        analysis,
        tasks,
        days: Vec::new(),
        skipped_future: Vec::new(),
        day,
        recurring: Vec::new(),
        missing: Vec::new(),
    };
    plan_days(&mut view, &existing, settings, today);
    Ok(view)
}

/// Drops what `existing` already holds; returns the days dropped of each task.
pub(crate) fn drop_logged(
    analysis: &mut ReportAnalysis,
    existing: &[TimeEntry],
    settings: &Settings,
) -> BTreeMap<String, Vec<Duplicate>> {
    let known: Vec<KnownWork> = existing
        .iter()
        .map(|e| KnownWork {
            date: e.spent_on,
            issue_id: e.issue.as_ref().map(|i| i.id),
            parent_id: None,
            text: e.comments.clone().unwrap_or_default(),
            hours: e.hours,
        })
        .collect();
    let duplicates = report::remove_duplicates(analysis, &known);
    drop_written_leave(analysis, existing, settings);
    duplicates
}

/// Works out each day's free hours, the recurring work that fits and the days without a report.
pub(crate) fn plan_days(
    view: &mut ReportView,
    existing: &[TimeEntry],
    settings: &Settings,
    today: NaiveDate,
) {
    let analysis = &view.analysis;
    let last = last_day(analysis, today, view.day);
    let mut days = Vec::new();
    let mut skipped_future = Vec::new();
    for date in analysis
        .period_from
        .iter_days()
        .take_while(|d| *d <= analysis.period_to)
    {
        if date > last {
            if settings.is_workday(date) {
                skipped_future.push(date);
            }
            continue;
        }
        let existing_hours: f64 = existing
            .iter()
            .filter(|e| e.spent_on == date)
            .map(|e| e.hours)
            .sum();
        let leave_hours: f64 = analysis
            .leave
            .iter()
            .filter(|l| l.date == date)
            .map(|l| l.hours)
            .sum();
        let workday = settings.is_workday(date);
        days.push(DayCapacity {
            date,
            workday,
            existing_hours,
            leave_hours,
            capacity: if workday {
                (settings.hours_per_day - existing_hours - leave_hours).max(0.0)
            } else {
                0.0
            },
            reserved: 0.0,
        });
    }

    report::reserve_leave(analysis, &mut days, settings.hours_per_day);
    let free: Vec<_> = days
        .iter()
        .map(|d| (d.date, d.capacity - d.reserved))
        .collect();
    let logged: Vec<_> = existing
        .iter()
        .filter_map(|e| e.issue.as_ref().map(|i| (e.spent_on, i.id)))
        .collect();
    let recurring = recurring::due(settings, &free, &logged);
    report::reserve_unmatched(analysis, &mut days, &recurring);
    let missing = if view.day.is_some() {
        Vec::new()
    } else {
        report::missing_days(analysis, &days)
    };
    view.days = days;
    view.skipped_future = skipped_future;
    view.recurring = recurring;
    view.missing = missing;
}

/// Leave the report tells of that is on Redmine already needs no reminder.
fn drop_written_leave(analysis: &mut ReportAnalysis, existing: &[TimeEntry], settings: &Settings) {
    let written = |date: NaiveDate| {
        existing.iter().any(|e| {
            e.spent_on == date
                && settings
                    .leave_types
                    .iter()
                    .any(|t| t.project_id == e.project.id)
        })
    };
    let (done, left) = std::mem::take(&mut analysis.unwritten_leave)
        .into_iter()
        .partition::<Vec<_>, _>(|l| written(l.date));
    analysis.unwritten_leave = left;
    for l in done {
        if !analysis.unwritten_leave.iter().any(|x| x.text == l.text) {
            let question = memory::leave_question(&l.text);
            analysis.questions.retain(|q| *q != question);
        }
    }
}

/// Checks the ids the model proposed actually exist and fit together.
async fn verify_task(client: &redmine_client::RedmineClient, task: ReportTask) -> TaskView {
    let mut problems = Vec::new();
    let parent = match task.parent_issue_id {
        Some(id) => match client.issue(id).await {
            Ok(i) => Some(IssueBrief::from(i)),
            Err(e) => {
                problems.push(format!("Không đọc được task cha #{id}: {e}"));
                None
            }
        },
        None => {
            problems.push("Chưa tìm được task cha, hãy nhập số issue.".into());
            None
        }
    };
    let existing_subtask = match task.existing_subtask_id {
        Some(id) => match client.issue(id).await {
            Ok(i)
                if parent
                    .as_ref()
                    .is_some_and(|p| i.parent.as_ref().map(|x| x.id) == Some(p.id)) =>
            {
                Some(IssueBrief::from(i))
            }
            Ok(_) => {
                problems.push(format!(
                    "#{id} không phải task con của task cha đã chọn; sẽ tạo task con mới."
                ));
                None
            }
            Err(_) => None,
        },
        None => None,
    };
    if task.parent_confidence < 0.6 && parent.is_some() {
        problems.push("AI không chắc chắn về task cha này, hãy kiểm tra.".into());
    }
    TaskView {
        task,
        parent,
        existing_subtask,
        problems,
        duplicates: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use logtime_core::{LeaveType, RecurringTask};
    use logtime_engine::Store;
    use redmine_client::{ClientOptions, RedmineClient};
    use wiremock::matchers::path;
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use ai_bridge::memory::{Memory, Remembered};
    use serde_json::{Value, json};

    use super::super::REPORT_KEY;
    use super::*;

    #[test]
    fn last_report_from_an_older_version_opens() {
        let store = Store::open_in_memory().unwrap();
        let old = json!({
            "text": "- Sửa feedback",
            "view": {
                "analysis": {"period_from": "2026-10-28", "period_to": "2026-10-28", "tasks": []},
                "tasks": [],
                "days": [{
                    "date": "2026-10-28", "workday": true,
                    "existing_hours": 0.0, "leave_hours": 0.0, "capacity": 8.0
                }],
                "skipped_future": []
            }
        });
        store.set_json(REPORT_KEY, &old).unwrap();

        let last: LastReport = store.get_json(REPORT_KEY).unwrap().unwrap();
        let view = last.view.unwrap();
        assert_eq!(last.text, "- Sửa feedback");
        assert_eq!(view.days[0].capacity, 8.0);
    }

    fn d(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 10, day).unwrap()
    }

    /// Redmine with one remembered task (#1) and `entries` already logged.
    async fn redmine(entries: Value) -> (MockServer, RedmineClient) {
        let server = MockServer::start().await;
        let total = entries.as_array().unwrap().len();
        Mock::given(path("/time_entries.json"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "time_entries": entries, "total_count": total, "offset": 0, "limit": 100
            })))
            .mount(&server)
            .await;
        let client = RedmineClient::new(&server.uri(), "key", ClientOptions::default()).unwrap();
        (server, client)
    }

    fn memory() -> Memory {
        let mut m = Memory::default();
        m.learn(Remembered {
            text: "Sửa feedback công nợ".into(),
            parent_id: 1,
            parent_subject: "Quản lý công nợ".into(),
            subtask_id: None,
            subtask_subject: "Sửa feedback công nợ".into(),
            project_hint: String::new(),
            comment: String::new(),
            uses: 0,
            last_used: d(20),
        });
        m
    }

    /// What `quick_report` shows for one day's report, and its hours.
    async fn quick_view(
        client: &RedmineClient,
        settings: &Settings,
        text: &str,
    ) -> (ReportView, f64) {
        let analysis = memory::quick_analysis(&memory(), text, d(29), Some(d(28))).unwrap();
        let view = build_view(client, settings, analysis, d(29), Some(d(28)))
            .await
            .unwrap();
        let plan = report::plan(&view.analysis, &view.days, &view.recurring, &[]);
        let hours = plan[0].allocations.iter().map(|a| a.hours).sum();
        (view, hours)
    }

    #[tokio::test]
    async fn quick_view_reserves_unknown_work() {
        let (_server, client) = redmine(json!([])).await;
        let text = "- Sửa feedback công nợ\n- Viết tài liệu API";
        let (view, hours) = quick_view(&client, &Settings::default(), text).await;
        assert_eq!((view.days[0].reserved, hours), (4.0, 4.0));
    }

    #[test]
    fn an_ai_analysis_reserves_nothing() {
        for day in [None, Some(d(28))] {
            let line = json!([{"date": "2026-10-28", "text": "Việc AI tự thêm"}]);
            let mut a: ReportAnalysis = serde_json::from_value(json!({
                "period_from": "2026-10-28", "period_to": "2026-10-28", "tasks": [],
                "unmatched": line, "unwritten_leave": line
            }))
            .unwrap();
            settle_dates(&mut a, d(29), day);
            assert!(a.unmatched.is_empty() && a.unwritten_leave.is_empty());
        }
    }

    #[tokio::test]
    async fn leave_on_redmine_is_not_reserved_twice() {
        let settings = Settings {
            leave_types: vec![LeaveType {
                project_id: 108,
                ..LeaveType::default()
            }],
            ..Settings::default()
        };
        let text = "- Sửa feedback công nợ\n- nghỉ buổi sáng";

        let (_server, client) = redmine(json!([])).await;
        let (view, hours) = quick_view(&client, &settings, text).await;
        assert_eq!((view.days[0].reserved, hours), (4.0, 4.0));
        assert_eq!(view.analysis.questions.len(), 1);

        let named = json!({"id": 1, "name": "x"});
        let (_server, client) = redmine(json!([{
            "id": 1, "project": {"id": 108, "name": "Annual Leave"}, "issue": {"id": 5},
            "user": named, "activity": named, "hours": 4.0, "comments": "", "spent_on": "2026-10-28"
        }]))
        .await;
        let (view, hours) = quick_view(&client, &settings, text).await;
        assert_eq!((view.days[0].reserved, hours), (0.0, 4.0));
        assert!(view.analysis.unwritten_leave.is_empty() && view.analysis.questions.is_empty());
    }

    #[tokio::test]
    async fn recurring_work_fits_in_what_the_leave_leaves() {
        let task = |id: &str, hours: f64| RecurringTask {
            id: id.into(),
            issue_id: 9,
            hours,
            ..RecurringTask::default()
        };
        let settings = Settings {
            recurring: vec![task("long", 5.0), task("daily", 1.0)],
            ..Settings::default()
        };
        // Work logged that day is not leave, whatever the report says.
        let named = json!({"id": 1, "name": "x"});
        let (_server, client) = redmine(json!([{
            "id": 1, "project": named, "issue": {"id": 5}, "user": named, "activity": named,
            "hours": 1.0, "comments": "", "spent_on": "2026-10-28"
        }]))
        .await;
        let text = "- Sửa feedback công nợ\n- nghỉ buổi sáng";
        let (view, hours) = quick_view(&client, &settings, text).await;
        let offered: Vec<_> = view.recurring.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(offered, vec!["daily"]);
        // 8h − 1h logged − 4h leave − 1h recurring.
        assert_eq!((view.days[0].reserved, hours), (4.0, 2.0));
    }

    #[test]
    fn an_ai_analysis_keeps_to_the_reported_days() {
        let analysis = || -> ReportAnalysis {
            let task = |key: &str, date: &str, source: &str| {
                json!({"key": key, "text": key, "parent_issue_id": 1, "existing_subtask_id": null,
                    "days": [{"date": date, "weight": 1.0, "source": source}]})
            };
            serde_json::from_value(json!({
                "period_from": "2026-10-26", "period_to": "2026-10-27",
                "tasks": [task("a", "2026-10-26", "report"), task("b", "2026-10-27", "plan")]
            }))
            .unwrap()
        };
        let mut week = analysis();
        settle_dates(&mut week, d(29), None);
        assert_eq!(week.reported, vec![d(26)]);
        let mut one = analysis();
        settle_dates(&mut one, d(29), Some(d(28)));
        assert_eq!((one.period_from, one.period_to), (d(28), d(28)));
    }

    #[test]
    fn leave_question_stays_for_the_other_day() {
        let settings = Settings {
            leave_types: vec![LeaveType {
                project_id: 108,
                ..LeaveType::default()
            }],
            ..Settings::default()
        };
        let text = "26/10:\n- nghỉ sáng\n27/10:\n- nghỉ sáng\n- Sửa feedback công nợ";
        let mut a = memory::quick_analysis(&memory(), text, d(29), None).unwrap();
        let named = json!({"id": 1, "name": "x"});
        let on_leave = |day: u32| -> TimeEntry {
            serde_json::from_value(json!({
                "id": day, "project": {"id": 108, "name": "Annual Leave"}, "issue": null, "user": named,
                "activity": named, "hours": 4.0, "comments": "", "spent_on": d(day)
            }))
            .unwrap()
        };
        drop_written_leave(&mut a, &[on_leave(26)], &settings);
        assert_eq!(a.unwritten_leave.len(), 1);
        assert_eq!(a.questions, vec![memory::leave_question("nghỉ sáng")]);
        drop_written_leave(&mut a, &[on_leave(26), on_leave(27)], &settings);
        assert!(a.unwritten_leave.is_empty() && a.questions.is_empty());
    }

    #[tokio::test]
    async fn leave_and_logged_hours_leave_less_to_split() {
        let logged = json!([{"id": 1, "project": {"id": 1, "name": "ABC"}, "issue": {"id": 5},
            "user": {"id": 7, "name": "Dev"}, "activity": {"id": 9, "name": "Dev"},
            "hours": 1.0, "comments": "", "spent_on": d(28)}]);
        let (_server, client) = redmine(logged).await;
        let analysis = json!({"period_from": d(28), "period_to": d(28), "tasks": [],
            "leave": [{"date": d(28), "hours": 4.0}]});
        let analysis = serde_json::from_value(analysis).unwrap();
        let view = build_view(&client, &Settings::default(), analysis, d(29), None).await;
        let day = &view.unwrap().days[0];
        assert_eq!(
            (day.existing_hours, day.leave_hours, day.capacity),
            (1.0, 4.0, 3.0)
        );
    }
}
