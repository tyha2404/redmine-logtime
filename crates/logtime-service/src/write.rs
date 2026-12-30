//! Writing to Redmine: one batch at a time, recorded before anything is sent.

use std::collections::HashMap;
use std::sync::atomic::Ordering;

use logtime_engine::model::{Batch, Op, OpStatus, WritePlan};
use logtime_engine::plan::{self, ApiCall};
use logtime_engine::{exec, fields, replace};
use redmine_client::{CustomField, RedmineClient};

use crate::{Failure, Service};

/// Holds the one write slot.
pub(crate) struct Writing<'a>(&'a Service);

impl Drop for Writing<'_> {
    fn drop(&mut self) {
        self.0.writing.store(false, Ordering::Release);
    }
}

impl Service {
    pub(crate) fn begin_write(&self) -> Result<Writing<'_>, Failure> {
        self.writing
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| Failure::new("busy", "Đang ghi một lô khác, đợi lô đó xong đã."))?;
        Ok(Writing(self))
    }

    pub(crate) fn redmine(&self) -> Result<RedmineClient, Failure> {
        self.client(None, None, self.settings().accept_invalid_certs)
    }

    async fn run(
        &self,
        client: &RedmineClient,
        batch_id: i64,
        assignee_id: u32,
        on_op: &mut (dyn FnMut(&Op) + Send),
    ) -> Result<Batch, Failure> {
        let store = self.store()?;
        let url = self.settings().redmine_url;
        let batch = exec::run_batch(store, client, batch_id, &url, assignee_id, &mut |op| {
            if let Some(error) = &op.error {
                tracing::warn!("batch {batch_id}, op {}: {error}", op.seq);
            }
            on_op(op);
        })
        .await?;
        if let Err(e) = fields::remember(store, &batch) {
            tracing::warn!("cannot remember the sub-task fields: {e}");
        }
        let count = |s| batch.ops.iter().filter(|o| o.status == s).count();
        tracing::info!(
            "batch {batch_id}: {} done, {} failed of {} ops",
            count(OpStatus::Done),
            count(OpStatus::Failed),
            batch.ops.len()
        );
        Ok(batch)
    }

    pub fn writing(&self) -> bool {
        self.writing.load(Ordering::Acquire)
    }

    /// Dry run: the requests that writing this plan would send.
    pub async fn preview_plan(&self, plan: WritePlan) -> Result<Vec<ApiCall>, Failure> {
        let ops = plan::build_ops(&plan)?;
        let me = self.redmine()?.current_user().await?;
        Ok(plan::preview(&ops, &plan, Some(me.id)))
    }

    /// Records the plan as a batch, then writes it. The user has confirmed it first. Failures stay
    /// in the batch for a retry.
    pub async fn write_plan(
        &self,
        mut plan: WritePlan,
        label: &str,
        on_op: &mut (dyn FnMut(&Op) + Send),
    ) -> Result<Batch, Failure> {
        let _writing = self.begin_write()?;
        let store = self.store()?;
        let url = self.settings().redmine_url;
        let client = self.redmine()?;
        let me = client.current_user().await?;
        // Checked against the hours Redmine holds now, not those the page was drawn with.
        let dates = || plan.items.iter().map(|i| i.date);
        let logged: Vec<_> = match (dates().min(), dates().max()) {
            (Some(from), Some(to)) => client
                .my_time_entries(from, to)
                .await?
                .into_iter()
                .map(|e| (e.spent_on, e.hours))
                .collect(),
            _ => Vec::new(),
        };
        plan::check_plan(&plan, &logged)?;
        if !plan.renames.is_empty() {
            let ids: Vec<u32> = plan.renames.iter().map(|r| r.issue_id).collect();
            let current = client.issues_by_ids(&ids).await?;
            plan::refresh_renames(&mut plan, &current)?;
        }
        let replaced = replace::find_replaced(store, &client, &plan, &url).await?;
        let ops = plan::build_ops(&plan)?;
        let batch_id = store.create_batch(label, &url, &ops)?;
        replace::retire(store, &replaced)?;
        self.run(&client, batch_id, me.id, on_op).await
    }

    /// Sends a batch's failed ops again; done ones are never repeated. `values` holds the custom
    /// field values chosen for refused sub-tasks, by key.
    pub async fn retry_batch(
        &self,
        batch_id: i64,
        values: HashMap<String, Vec<CustomField>>,
        on_op: &mut (dyn FnMut(&Op) + Send),
    ) -> Result<Batch, Failure> {
        let _writing = self.begin_write()?;
        let client = self.redmine()?;
        let me = client.current_user().await?;
        let store = self.store()?;
        if !values.is_empty() {
            store.set_subtask_fields(batch_id, &values)?;
        }
        store.reset_failed(batch_id)?;
        self.run(&client, batch_id, me.id, on_op).await
    }

    /// Continues a batch that was interrupted, e.g. by the app closing mid-way.
    pub async fn resume_batch(
        &self,
        batch_id: i64,
        on_op: &mut (dyn FnMut(&Op) + Send),
    ) -> Result<Batch, Failure> {
        let _writing = self.begin_write()?;
        let client = self.redmine()?;
        let me = client.current_user().await?;
        self.run(&client, batch_id, me.id, on_op).await
    }

    /// The latest `count` batches, newest first.
    pub fn batches(&self, count: u32) -> Result<Vec<Batch>, Failure> {
        Ok(self.store()?.list_batches(count)?)
    }
}
