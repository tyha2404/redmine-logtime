//! The last step before Redmine: what will be created and logged, an explicit "Ghi ngay", then
//! what Redmine answered, with a retry.

mod confirm;
mod result;

use gpui_kit::component::{WindowExt as _, v_flex};
use gpui_kit::*;
use logtime_service::draft::Phase;
use logtime_service::model::{Batch, Op, WritePlan};
use logtime_service::{FieldRequest, words};

use crate::field_form::{FieldForm, refused_subtasks};
use crate::widgets::{Tone, note};
use crate::{leaving, model, runtime};

/// Told what Redmine answered to a write or a retry. Called at once, so that quitting with the
/// result still on screen cannot leave the report ready to be written again.
type OnAnswer = Box<dyn Fn(&Batch, &mut App)>;

pub struct WriteDialog {
    plan: WritePlan,
    phase: Phase,
    /// The user ticked that new sub-tasks may be created.
    ack: bool,
    /// The requests a write would send, while they are shown.
    preview: Option<SharedString>,
    previewing: bool,
    fields: Entity<FieldForm>,
    error: Option<SharedString>,
    on_answer: OnAnswer,
    _subs: Vec<Subscription>,
}

/// Asks the user to confirm `plan`, then writes it.
pub fn ask(
    plan: WritePlan,
    on_answer: impl Fn(&Batch, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let dialog = cx.new(|cx| WriteDialog::new(plan, Box::new(on_answer), cx));
    window.open_dialog(cx, move |frame, _, cx| {
        // Writing cannot be interrupted, so neither can the dialog.
        let free = !dialog.read(cx).phase.busy();
        frame
            .w(px(560.))
            .close_button(false)
            .overlay_closable(false)
            .keyboard(free)
            .child(dialog.clone())
    });
}

impl WriteDialog {
    fn new(plan: WritePlan, on_answer: OnAnswer, cx: &mut Context<Self>) -> Self {
        let fields = cx.new(|_| FieldForm::default());
        // Fields known to be needed, unless they were chosen before.
        let open = plan.subtasks.iter().filter(|s| s.custom_fields.is_empty());
        let requests = open.map(|subtask| FieldRequest {
            subtask: subtask.clone(),
            error: None,
        });
        let requests = requests.collect();
        fields.update(cx, |form, cx| form.ask(requests, cx));
        let mut shown = fields.read(cx).values();
        let sub = cx.observe(&fields, move |this, fields, cx| {
            // A preview follows the values chosen.
            let now = fields.read(cx).values();
            if std::mem::replace(&mut shown, now.clone()) != now && this.previewing {
                this.read_preview(cx);
            }
            cx.notify();
        });
        Self {
            plan,
            phase: Phase::default(),
            ack: false,
            preview: None,
            previewing: false,
            fields,
            error: None,
            on_answer,
            _subs: vec![sub],
        }
    }

    fn close(&self, window: &mut Window, cx: &mut App) {
        if !self.phase.busy() {
            window.close_dialog(cx);
        }
    }

    /// The plan with the field values chosen here.
    fn full_plan(&self, cx: &App) -> WritePlan {
        let values = self.fields.read(cx).values();
        let mut plan = self.plan.clone();
        for subtask in &mut plan.subtasks {
            if let Some(chosen) = values.get(&subtask.key) {
                subtask.custom_fields = chosen.clone();
            }
        }
        plan
    }

    fn toggle_preview(&mut self, cx: &mut Context<Self>) {
        self.previewing = !self.previewing;
        self.preview = None;
        if self.previewing {
            self.read_preview(cx);
        }
        cx.notify();
    }

    fn read_preview(&mut self, cx: &mut Context<Self>) {
        let service = model::service(cx);
        let plan = self.full_plan(cx);
        cx.spawn(async move |dialog, cx| {
            let answer = runtime::run(async move { service.preview_plan(plan).await }).await;
            let _ = dialog.update(cx, |dialog, cx| {
                match answer {
                    Ok(calls) => {
                        let calls = calls.iter().map(|call| {
                            let body = serde_json::to_string_pretty(&call.body);
                            let (method, path) = (call.method, &call.path);
                            format!("{method} {path}\n{}", body.unwrap_or_default())
                        });
                        let text = calls.collect::<Vec<_>>().join("\n\n");
                        dialog.preview = Some(text.into());
                    }
                    Err(failure) => {
                        dialog.previewing = false;
                        let text = format!("Không xem trước được: {}", failure.message);
                        dialog.error = Some(text.into());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Runs the write, or the retry of the batch on screen, showing each op as Redmine answers.
    fn send(&mut self, cx: &mut Context<Self>) {
        if self.phase.busy() || self.fields.read(cx).unsettled() {
            return;
        }
        let retry = match &self.phase {
            Phase::Done(batch) => Some(batch.id),
            _ => None,
        };
        let service = model::service(cx);
        let (plan, label) = (self.full_plan(cx), words::batch_label(&self.plan));
        let values = self.fields.read(cx).values().into_iter().collect();
        self.phase.start();
        self.error = None;
        cx.notify();
        let (progress, mut ops) = tokio::sync::mpsc::unbounded_channel::<Op>();
        cx.spawn(async move |dialog, cx| {
            while let Some(op) = ops.recv().await {
                let _ = dialog.update(cx, |dialog, cx| {
                    dialog.phase.progress(op);
                    cx.notify();
                });
            }
        })
        .detach();
        // Held until the answer: when the window is closed meanwhile, what was written still has to
        // reach the report or form it came from.
        let dialog = cx.entity();
        let sending = leaving::sending(cx);
        cx.spawn(async move |_, cx| {
            let answer = runtime::run(async move {
                let mut on_op = |op: &Op| {
                    let _ = progress.send(op.clone());
                };
                match retry {
                    Some(id) => service.retry_batch(id, values, &mut on_op).await,
                    None => service.write_plan(plan, &label, &mut on_op).await,
                }
            })
            .await;
            drop(sending);
            dialog.update(cx, |dialog, cx| {
                match answer {
                    Ok(batch) => dialog.answered(batch, cx),
                    // Refused as a whole: back to where it came from.
                    Err(failure) => {
                        let again = if retry.is_some() { "lại " } else { "" };
                        let message = format!("Chưa ghi {again}được: {}", failure.message);
                        dialog.error = Some(message.into());
                        dialog.phase.rejected();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn answered(&mut self, batch: Batch, cx: &mut Context<Self>) {
        let refused = refused_subtasks(&batch.ops);
        self.fields.update(cx, |form, cx| form.ask(refused, cx));
        (self.on_answer)(&batch, cx);
        self.phase = Phase::Done(batch.clone());
        model::written(batch, cx);
    }
}

impl Render for WriteDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match self.phase {
            Phase::Confirm => self.confirm_body(window, cx),
            _ => self.result_body(window, cx),
        };
        let error = self.error.clone();
        v_flex()
            .gap_3()
            .children(error.map(|e| note("write-error", e, Tone::Bad, cx)))
            .child(body)
    }
}

/// The dialog's heading, which changes with what it is doing.
fn heading(text: String) -> impl IntoElement {
    use gpui_kit::base::TestSupportExt as _;
    div()
        .id("write-title")
        .test_support()
        .aria_label(text.clone())
        .text_lg()
        .font_weight(FontWeight::BOLD)
        .child(text)
}
