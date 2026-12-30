//! Where the write dialog is: asking, sending, or showing what Redmine answered.

use logtime_engine::model::{Batch, Op};

#[derive(Debug, Clone, Default, PartialEq)]
pub enum Phase {
    #[default]
    Confirm,
    Running {
        ops: Vec<Op>,
        /// The batch being sent again, when this is a retry.
        retry: Option<Batch>,
    },
    Done(Batch),
}

impl Phase {
    pub fn busy(&self) -> bool {
        matches!(self, Self::Running { .. })
    }

    /// Sends the plan, or what failed of the batch on screen.
    pub fn start(&mut self) {
        *self = match std::mem::take(self) {
            Self::Done(batch) => Self::Running {
                ops: batch.ops.clone(),
                retry: Some(batch),
            },
            Self::Confirm => Self::Running {
                ops: Vec::new(),
                retry: None,
            },
            running => running,
        };
    }

    /// Redmine answered one op.
    pub fn progress(&mut self, op: Op) {
        let Self::Running { ops, .. } = self else {
            return;
        };
        match ops.iter_mut().find(|o| o.id == op.id) {
            Some(shown) => *shown = op,
            None => ops.push(op),
        }
    }

    /// A write or retry was refused as a whole, e.g. no connection: back to the step it came from.
    /// A retry that stopped midway keeps what it did write.
    pub fn rejected(&mut self) {
        *self = match std::mem::take(self) {
            Self::Running {
                ops,
                retry: Some(batch),
            } => Self::Done(Batch { ops, ..batch }),
            Self::Running { retry: None, .. } => Self::Confirm,
            other => other,
        };
    }

    pub fn ops(&self) -> &[Op] {
        match self {
            Self::Confirm => &[],
            Self::Running { ops, .. } => ops,
            Self::Done(batch) => &batch.ops,
        }
    }
}

#[cfg(test)]
mod tests {
    use logtime_engine::model::{OpPayload, OpStatus, PlanItem, Target};

    use super::*;

    fn op(id: i64, status: OpStatus) -> Op {
        let item = PlanItem {
            id: format!("item-{id}"),
            date: chrono::NaiveDate::from_ymd_opt(2026, 10, 26).unwrap(),
            target: Target::Issue {
                issue_id: 1,
                label: "#1".into(),
            },
            hours: 1.0,
            activity_id: None,
            comments: String::new(),
            kind: Default::default(),
        };
        Op {
            id,
            seq: id,
            payload: OpPayload::CreateTimeEntry(item),
            status,
            result_id: None,
            error: None,
        }
    }

    fn batch(ops: Vec<Op>) -> Batch {
        Batch {
            id: 7,
            created_at: String::new(),
            label: String::new(),
            redmine_url: String::new(),
            ops,
        }
    }

    #[test]
    fn a_refused_retry_keeps_the_result() {
        let mut phase = Phase::default();
        phase.start();
        assert!(phase.busy() && phase.ops().is_empty());
        phase.rejected();
        assert_eq!(phase, Phase::Confirm, "a refused write asks again");

        let first = batch(vec![
            op(1, OpStatus::Done),
            op(2, OpStatus::Failed),
            op(3, OpStatus::Failed),
        ]);
        phase = Phase::Done(first.clone());
        phase.start();
        assert_eq!(phase.ops(), first.ops, "the earlier result stays on screen");
        phase.progress(op(2, OpStatus::Running));
        phase.progress(op(2, OpStatus::Done));
        phase.rejected();
        let statuses: Vec<_> = phase.ops().iter().map(|o| o.status).collect();
        assert_eq!(
            statuses,
            [OpStatus::Done, OpStatus::Done, OpStatus::Failed],
            "what the retry wrote is kept"
        );
        assert!(matches!(&phase, Phase::Done(b) if b.id == 7));

        phase = Phase::Confirm;
        phase.start();
        phase.progress(op(1, OpStatus::Done));
        assert_eq!(phase.ops().len(), 1, "a new op joins the list");

        let before = Phase::Done(first);
        let mut still = before.clone();
        still.rejected();
        assert_eq!(still, before, "nothing was running");
    }
}
