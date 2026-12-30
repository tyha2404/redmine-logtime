//! The custom fields Redmine requires on new sub-tasks: looked up, suggested, and chosen here.

use std::collections::HashMap;

use gpui_kit::component::Sizable as _;
use gpui_kit::component::h_flex;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::*;
use logtime_service::draft::{FieldValues, Fields, show_value};
use logtime_service::model::{Op, OpPayload, OpStatus};
use logtime_service::{FieldChoice, FieldRequest};
use serde_json::Value;

use crate::widgets::{Choice, Tone, field, note, text_box};
use crate::{model, runtime};

#[derive(Default)]
pub struct FieldForm {
    fields: Fields,
    pub loading: bool,
    error: Option<SharedString>,
    /// Boxes of the fields without a list of values, by sub-task and field.
    boxes: HashMap<(String, u32), (Entity<InputState>, Subscription)>,
    /// Only the answer to the newest question is kept.
    asked: u64,
}

/// The sub-tasks a batch could not create, with what Redmine said.
pub fn refused_subtasks(ops: &[Op]) -> Vec<FieldRequest> {
    ops.iter()
        .filter(|op| op.status == OpStatus::Failed)
        .filter_map(|op| match &op.payload {
            OpPayload::CreateSubtask(subtask) => Some(FieldRequest {
                subtask: subtask.clone(),
                error: op.error.clone(),
            }),
            _ => None,
        })
        .collect()
}

impl FieldForm {
    pub fn values(&self) -> FieldValues {
        self.fields.values()
    }

    /// Something still has to be chosen or looked up.
    pub fn unsettled(&self) -> bool {
        self.loading || self.fields.missing()
    }

    /// Looks up what these sub-tasks need, when that changed.
    pub fn ask(&mut self, requests: Vec<FieldRequest>, cx: &mut Context<Self>) {
        if self.fields.ask(requests) {
            self.reload(cx);
        }
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.asked += 1;
        self.error = None;
        let (asked, requests) = (self.asked, self.fields.requests().to_vec());
        self.loading = !requests.is_empty();
        cx.notify();
        if requests.is_empty() {
            return;
        }
        let service = model::service(cx);
        let sent = requests.clone();
        cx.spawn(async move |form, cx| {
            let answer = runtime::run(async move { service.subtask_fields(sent).await }).await;
            let _ = form.update(cx, |form, cx| {
                if form.asked != asked {
                    return;
                }
                form.loading = false;
                match answer {
                    Ok(rows) => form.fields.found(&requests, rows),
                    Err(failure) => {
                        let text =
                            format!("Không đọc được trường của task con: {}", failure.message);
                        form.error = Some(text.into());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn pick(&mut self, key: &str, field: u32, value: Value, cx: &mut Context<Self>) {
        self.fields.pick(key, field, value);
        cx.notify();
    }

    fn list(
        &self,
        key: &str,
        choice: &FieldChoice,
        shown: &str,
        disabled: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut options: Vec<Value> = choice.options.iter().map(|o| o.value.clone()).collect();
        // A remembered value may not be among the similar issues any more.
        let suggested = choice.value.iter().filter(|v| !show_value(v).is_empty());
        for value in suggested {
            if !options.contains(value) {
                options.insert(0, value.clone());
            }
        }
        let labels: Vec<String> = options.iter().map(show_value).collect();
        let chosen = labels.iter().position(|l| l == shown && !l.is_empty());
        let (form, key, field) = (cx.entity(), key.to_string(), choice.id);
        Choice::new(format!("field-{field}"), labels, chosen, move |n, _, cx| {
            let value = options[n].clone();
            form.update(cx, |form, cx| form.pick(&key, field, value, cx));
        })
        .empty(format!("Chọn {}", choice.name))
        .disabled(disabled)
        .into_any_element()
    }

    fn typed(
        &mut self,
        key: &str,
        choice: &FieldChoice,
        shown: &str,
        disabled: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let at = (key.to_string(), choice.id);
        let (state, _) = self.boxes.entry(at.clone()).or_insert_with(|| {
            let shown = shown.to_string();
            let state = cx.new(|cx| InputState::new(window, cx).default_value(shown));
            let sub = cx.subscribe(&state, move |form, state, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let text = state.read(cx).value().to_string();
                    form.pick(&at.0, at.1, Value::String(text), cx);
                }
            });
            (state, sub)
        });
        let id = SharedString::from(format!("field-{}", choice.id));
        let input = Input::new(state).small().disabled(disabled);
        text_box(id, state, shown.to_string(), input).into_any_element()
    }

    /// One control per field of sub-task `key`; nothing when it needs none.
    pub fn row(
        &mut self,
        key: &str,
        disabled: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let choices = self.fields.of(key).to_vec();
        let values = self.fields.values().remove(key)?;
        let mut controls = Vec::new();
        for choice in &choices {
            let value = values.iter().find(|v| v.id == choice.id);
            let shown = value.map(|v| show_value(&v.value)).unwrap_or_default();
            let control = if choice.options.is_empty() && choice.value.is_none() {
                self.typed(key, choice, &shown, disabled, window, cx)
            } else {
                self.list(key, choice, &shown, disabled, cx)
            };
            controls.push(field(choice.name.clone(), control, cx));
        }
        let id = SharedString::from(format!("fields-{key}"));
        let row = h_flex().id(id).flex_wrap().gap_2().children(controls);
        Some(row.into_any_element())
    }

    /// What the lookup is doing, or why it found nothing for the `refused` sub-tasks.
    pub fn note(&self, refused: bool, cx: &App) -> Option<AnyElement> {
        let (text, tone): (SharedString, _) = if self.loading {
            let text = "Đang tìm các trường bắt buộc của task con…";
            (text.into(), Tone::Muted)
        } else if let Some(error) = &self.error {
            (error.clone(), Tone::Bad)
        } else if refused && self.fields.values().is_empty() {
            let text =
                "Không tìm thấy trường bị báo thiếu trên các issue tương tự để chọn giá trị.";
            (text.into(), Tone::Muted)
        } else {
            return None;
        };
        Some(note("fields-note", text, tone, cx).into_any_element())
    }
}
