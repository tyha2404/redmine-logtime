//! The report: analysed by the agent or matched against past work, then checked on Redmine.

mod memory;
mod profile;
mod view;

use std::sync::atomic::Ordering;

use ai_bridge::Progress;
use ai_bridge::profile::to_instructions;
use ai_bridge::report::{self, ReportAnalysis, ReportContext};
use chrono::{Local, NaiveDate};
use redmine_client::TimeEntry;

pub use memory::Learned;
pub use view::{IssueBrief, LastReport, ReportView, TaskView};
use view::{build_view, settle_dates, work_activities};
pub(crate) use view::{drop_logged, plan_days};

use crate::{Failure, Service};

const REPORT_KEY: &str = "last_report";

/// Where a report is kept: the report page has one slot, each calendar day its own.
fn report_key(day: Option<NaiveDate>) -> String {
    match day {
        Some(d) => format!("day_report:{d}"),
        None => REPORT_KEY.to_string(),
    }
}

fn require_text(text: &str) -> Result<(), Failure> {
    if text.trim().is_empty() {
        return Err(Failure::new(
            "empty",
            "Nhập báo cáo công việc vào trước đã.",
        ));
    }
    Ok(())
}

/// Releases the one AI slot when the job ends.
pub(crate) struct AiJob<'a>(&'a Service);

impl Drop for AiJob<'_> {
    fn drop(&mut self) {
        self.0.ai_running.store(false, Ordering::Release);
    }
}

impl Service {
    pub(crate) fn begin_ai(&self) -> Result<AiJob<'_>, Failure> {
        self.ai_running
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| Failure::new("busy", "AI đang chạy một việc khác."))?;
        self.ai_cancel.store(false, Ordering::Release);
        Ok(AiJob(self))
    }

    /// What was last typed and analysed for this slot.
    pub fn last_report(&self, day: Option<NaiveDate>) -> Result<LastReport, Failure> {
        Ok(self
            .store()?
            .get_json(&report_key(day))?
            .unwrap_or_default())
    }

    fn save_report(
        &self,
        text: &str,
        day: Option<NaiveDate>,
        view: Option<ReportView>,
    ) -> Result<(), Failure> {
        let last = LastReport {
            text: text.to_string(),
            day,
            view,
        };
        Ok(self.store()?.set_json(&report_key(day), &last)?)
    }

    /// Forgets the analysis once its plan is written or dropped, keeping the text, so the same
    /// report is not written twice when the app opens again.
    pub fn clear_last_report(&self, day: Option<NaiveDate>) -> Result<(), Failure> {
        let mut last = self.last_report(day)?;
        last.view = None;
        Ok(self.store()?.set_json(&report_key(day), &last)?)
    }

    /// The user's time entries now on the days of `view`, for `Draft::recheck`.
    pub async fn logged_since(&self, view: &ReportView) -> Result<Vec<TimeEntry>, Failure> {
        let today = Local::now().date_naive();
        view::logged(&self.redmine()?, &view.analysis, today, view.day).await
    }

    /// Report text → tasks with verified parent issues and each day's free hours. With `day`, the
    /// text is that one calendar day's report. Work already logged for a day is left out.
    pub async fn analyze_report(
        &self,
        text: String,
        day: Option<NaiveDate>,
        on_progress: &mut (dyn FnMut(Progress) + Send),
    ) -> Result<ReportView, Failure> {
        require_text(&text)?;
        let _job = self.begin_ai()?;
        self.save_report(&text, day, None)?;

        let settings = self.settings();
        let client = self.client(None, None, settings.accept_invalid_certs)?;
        let mcp = self.redmine_mcp(&settings)?;
        let profile_md = self.profile()?.as_ref().map(to_instructions);
        let memory = self.memory()?;
        let known_tasks = memory.prompt_hint();
        let today = Local::now().date_naive();
        let activities = work_activities(&client, &settings).await;

        let prompt = report::prompt(
            &report::tidy_report(&text),
            &ReportContext {
                today,
                hours_per_day: settings.hours_per_day,
                workdays: &settings.workdays,
                profile: profile_md.as_deref(),
                day,
                known_tasks: known_tasks.as_deref(),
                activities: &activities,
            },
        );
        let mut analysis: ReportAnalysis = self
            .run_agent(&prompt, &report::schema(), Some(&mcp), on_progress)
            .await?;
        settle_dates(&mut analysis, today, day);
        // An id outside the offered list is a guess: drop it (the default applies).
        for task in &mut analysis.tasks {
            if task
                .activity_id
                .is_some_and(|id| !activities.iter().any(|(a, _)| *a == id))
            {
                task.activity_id = None;
            }
        }
        // The user's earlier choice beats a fresh guess for the same work.
        let remembered = memory.apply(&mut analysis);
        tracing::info!(
            "report analysed: {} tasks ({remembered} remembered), {} leave days, {} questions",
            analysis.tasks.len(),
            analysis.leave.len(),
            analysis.questions.len()
        );
        on_progress(Progress {
            text: "Kiểm tra lại issue và việc đã log trên Redmine".into(),
        });
        let view = build_view(&client, &settings, analysis, today, day).await?;
        self.save_report(&text, day, Some(view.clone()))?;
        Ok(view)
    }
}
