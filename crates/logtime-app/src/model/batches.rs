//! The writes made so far, as the history lists them. The app has one list: a write made anywhere
//! brings it up to date.

use std::collections::HashMap;

use gpui_kit::*;
use logtime_service::draft::FieldValues;
use logtime_service::model::{Batch, Op};

use crate::{leaving, model, runtime};

/// Batches read at first, and added by "Xem các lần ghi cũ hơn".
const STEP: u32 = 50;

pub struct Batches {
    /// None until they are read.
    pub list: Option<Vec<Batch>>,
    pub error: Option<SharedString>,
    /// The batch being written again.
    pub busy: Option<i64>,
    count: u32,
}

impl Batches {
    pub fn new(cx: &mut Context<Self>) -> Self {
        cx.observe_global::<model::Written>(|batches, cx| batches.reload(cx))
            .detach();
        Self {
            list: None,
            error: None,
            busy: None,
            count: STEP,
        }
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let (service, count) = (model::service(cx), self.count);
        self.error = None;
        cx.spawn(async move |batches, cx| {
            let answer = runtime::run(async move { service.batches(count) }).await;
            let _ = batches.update(cx, |batches, cx| {
                match answer {
                    Ok(list) => batches.list = Some(list),
                    Err(failure) => batches.error = Some(failure.message.into()),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// There may be older batches than those listed.
    pub fn has_more(&self) -> bool {
        self.list
            .as_ref()
            .is_some_and(|l| l.len() as u32 >= self.count)
    }

    pub fn show_more(&mut self, cx: &mut Context<Self>) {
        self.count += STEP;
        self.reload(cx);
    }

    fn progress(&mut self, batch: i64, op: Op) {
        let batches = self.list.iter_mut().flatten();
        for known in batches.filter(|b| b.id == batch).flat_map(|b| &mut b.ops) {
            if known.id == op.id {
                *known = op;
                return;
            }
        }
    }

    /// Sends the failed ops of `id` again with the field values chosen, or the ops an interruption
    /// left when `resume`. One batch at a time.
    pub fn send(&mut self, id: i64, resume: bool, values: FieldValues, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        self.busy = Some(id);
        self.error = None;
        cx.notify();
        let sending = leaving::sending(cx);
        let service = model::service(cx);
        let values: HashMap<_, _> = values.into_iter().collect();
        let (progress, mut ops) = tokio::sync::mpsc::unbounded_channel::<Op>();
        cx.spawn(async move |batches, cx| {
            while let Some(op) = ops.recv().await {
                let _ = batches.update(cx, |batches, cx| {
                    batches.progress(id, op);
                    cx.notify();
                });
            }
        })
        .detach();
        cx.spawn(async move |batches, cx| {
            let answer = runtime::run(async move {
                let mut on_op = |op: &Op| {
                    let _ = progress.send(op.clone());
                };
                if resume {
                    service.resume_batch(id, &mut on_op).await
                } else {
                    service.retry_batch(id, values, &mut on_op).await
                }
            })
            .await;
            drop(sending);
            let _ = batches.update(cx, |batches, cx| {
                batches.busy = None;
                match answer {
                    Ok(batch) => model::written(batch, cx),
                    Err(failure) => {
                        // What did get through still shows.
                        batches.reload(cx);
                        batches.error =
                            Some(format!("Chưa ghi lại được: {}", failure.message).into());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}
