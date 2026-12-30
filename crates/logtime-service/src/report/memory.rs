//! Remembered task choices, and "Khớp nhanh": the report matched against them without an agent.

use ai_bridge::memory::{self, Memory, Remembered};
use chrono::{Local, NaiveDate};

use super::require_text;
use super::view::{ReportView, build_view};
use crate::{Failure, Service};

const MEMORY_KEY: &str = "task_memory";

/// What the user settled on for one task, remembered after a write.
#[derive(Debug, Clone, PartialEq)]
pub struct Learned {
    pub text: String,
    pub parent_id: u32,
    pub parent_subject: String,
    pub subtask_id: Option<u32>,
    pub subtask_subject: String,
    pub project_hint: String,
    pub comment: String,
}

impl Service {
    pub(super) fn memory(&self) -> Result<Memory, Failure> {
        Ok(self.store()?.get_json(MEMORY_KEY)?.unwrap_or_default())
    }

    /// "Khớp nhanh": the report matched against tasks logged before, without an agent.
    pub async fn quick_report(
        &self,
        text: String,
        day: Option<NaiveDate>,
    ) -> Result<ReportView, Failure> {
        require_text(&text)?;
        let settings = self.settings();
        let client = self.client(None, None, settings.accept_invalid_certs)?;
        let today = Local::now().date_naive();
        let analysis = memory::quick_analysis(&self.memory()?, &text, today, day)
            .map_err(|message| Failure::new("no_match", message))?;
        let view = build_view(&client, &settings, analysis, today, day).await?;
        self.save_report(&text, day, Some(view.clone()))?;
        Ok(view)
    }

    /// Remembers each written task's parent and sub-task for the next report.
    pub fn remember_tasks(&self, tasks: Vec<Learned>) -> Result<usize, Failure> {
        let mut memory = self.memory()?;
        let today = Local::now().date_naive();
        for t in tasks {
            memory.learn(Remembered {
                text: t.text,
                parent_id: t.parent_id,
                parent_subject: t.parent_subject,
                subtask_id: t.subtask_id,
                subtask_subject: t.subtask_subject,
                project_hint: t.project_hint,
                comment: t.comment,
                uses: 0,
                last_used: today,
            });
        }
        self.store()?.set_json(MEMORY_KEY, &memory)?;
        Ok(memory.len())
    }

    /// How many tasks are remembered.
    pub fn memory_count(&self) -> Result<usize, Failure> {
        Ok(self.memory()?.len())
    }

    /// Forgets every remembered task; Redmine is not touched.
    pub fn forget_memory(&self) -> Result<(), Failure> {
        Ok(self.store()?.set_json(MEMORY_KEY, &Memory::default())?)
    }
}
