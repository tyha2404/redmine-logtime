//! One write: a line that sums it up, and its items once opened.

use gpui_kit::base::{Disableable as _, TestSupportExt as _};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use logtime_service::model::{Batch, Op, OpPayload, OpStatus};
use logtime_service::words;

use super::HistoryPage;
use crate::field_form::refused_subtasks;
use crate::fmt;
use crate::motion::enter;
use crate::widgets::{Tone, card, note};

fn count(batch: &Batch, status: OpStatus) -> usize {
    let main = batch.ops.iter().filter(|o| words::is_main(o));
    main.filter(|o| o.status == status).count()
}

fn interrupted(batch: &Batch) -> bool {
    let left = |o: &Op| matches!(o.status, OpStatus::Pending | OpStatus::Running);
    batch.ops.iter().any(left)
}

/// "2 đã ghi", "1 lỗi", "1 task con".
fn counts(batch: &Batch) -> Vec<(String, Tone)> {
    let (verb, _) = words::what(&batch.ops);
    let made =
        |o: &&Op| matches!(o.payload, OpPayload::CreateSubtask(_)) && o.status == OpStatus::Done;
    let states = [
        (
            count(batch, OpStatus::Done),
            format!("đã {verb}"),
            Tone::Good,
        ),
        (count(batch, OpStatus::Failed), "lỗi".into(), Tone::Bad),
        (
            count(batch, OpStatus::Undone),
            "đã hoàn tác".into(),
            Tone::Muted,
        ),
        (
            count(batch, OpStatus::Replaced),
            "chuyển sang lần ghi sau".into(),
            Tone::Muted,
        ),
        (
            batch.ops.iter().filter(made).count(),
            "task con".into(),
            Tone::Muted,
        ),
    ];
    let known = states.into_iter().filter(|(n, ..)| *n > 0);
    let mut counts: Vec<_> = known
        .map(|(n, what, tone)| (format!("{n} {what}"), tone))
        .collect();
    if interrupted(batch) {
        counts.push(("bị gián đoạn".into(), Tone::Warn));
    }
    counts
}

fn tone(status: OpStatus) -> Tone {
    match status {
        OpStatus::Done => Tone::Good,
        OpStatus::Failed => Tone::Bad,
        OpStatus::Pending | OpStatus::Running => Tone::Warn,
        OpStatus::Undone | OpStatus::Replaced => Tone::Muted,
    }
}

impl HistoryPage {
    fn head(&self, batch: &Batch, open: bool, cx: &mut Context<Self>) -> AnyElement {
        let time = fmt::timestamp(&batch.created_at);
        let counts = counts(batch);
        let said = counts.iter().map(|(text, _)| text.as_str());
        let said: Vec<&str> = [time.as_str(), &batch.label]
            .into_iter()
            .chain(said)
            .collect();
        let said = said.join(", ");
        let muted = cx.theme().muted_foreground;
        let id = batch.id;
        let arrow = if open {
            IconName::ChevronDown
        } else {
            IconName::ChevronRight
        };
        let counts = counts.into_iter().map(|(text, tone)| {
            div()
                .flex_shrink_0()
                .text_xs()
                .text_color(tone.color(cx))
                .child(text)
        });
        let line = h_flex()
            .w_full()
            .min_w_0()
            .gap_2()
            .child(Icon::new(arrow).xsmall())
            .child(
                div()
                    .flex_shrink_0()
                    .text_xs()
                    .text_color(muted)
                    .child(time),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(batch.label.clone()),
            )
            .children(counts.collect::<Vec<_>>());
        Button::new(("batch", id as usize))
            .ghost()
            .small()
            .w_full()
            .accessibility_label(said)
            .aria_expanded(open)
            .child(line)
            .on_click(cx.listener(move |this, _, _, cx| this.toggle(id, cx)))
            .into_any_element()
    }

    fn op(
        &self,
        n: usize,
        op: &Op,
        batch: &Batch,
        busy: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut text = words::describe(op, &batch.ops);
        if op.status == OpStatus::Replaced {
            text.push_str(" (chuyển sang lần ghi sau)");
        }
        let error = op.error.clone();
        let said = [Some(text.clone()), error.clone()];
        let said = said.into_iter().flatten().collect::<Vec<_>>().join(". ");
        let fields = match &op.payload {
            OpPayload::CreateSubtask(s) if op.status == OpStatus::Failed => {
                let form = self.fields.clone();
                form.update(cx, |form, cx| form.row(&s.key, busy, window, cx))
            }
            _ => None,
        };
        let mark = div()
            .flex_shrink_0()
            .w_4()
            .text_color(tone(op.status).color(cx))
            .child(words::mark(op.status));
        let line = h_flex()
            .id(SharedString::from(format!("history-op-{n}")))
            .test_support()
            .aria_label(said)
            .items_start()
            .gap_2()
            .child(mark)
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(text)
                    .children(error.map(|e| div().text_color(cx.theme().danger).child(e))),
            );
        v_flex()
            .gap_1()
            .text_sm()
            .child(line)
            .children(fields.map(|f| div().pl_6().child(f)))
            .into_any_element()
    }

    /// Sending what is left, when something is.
    fn send_button(&self, batch: &Batch, cx: &mut Context<Self>) -> Option<Button> {
        let busy = self.model.read(cx).busy;
        let (id, failed, resume) = (batch.id, count(batch, OpStatus::Failed), interrupted(batch));
        // While it is being sent the batch looks interrupted: the button stays what it was.
        let running = busy == Some(id);
        let (name, label) = if running {
            ("history-retry-failed", "Đang ghi…".to_string())
        } else if resume {
            ("history-resume", "Tiếp tục ghi phần còn lại".into())
        } else if failed > 0 {
            ("history-retry-failed", format!("Thử lại {failed} mục lỗi"))
        } else {
            return None;
        };
        let unsettled = !resume && self.fields.read(cx).unsettled();
        let send = Button::new(name)
            .primary()
            .small()
            .label(label)
            .disabled(busy.is_some() || unsettled);
        Some(send.on_click(cx.listener(move |this, _, _, cx| {
            let values = this.fields.read(cx).values();
            this.model
                .update(cx, |m, cx| m.send(id, resume, values, cx));
        })))
    }

    pub(super) fn batch(
        &mut self,
        batch: &Batch,
        open: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let head = self.head(batch, open, cx);
        if !open {
            return card(cx).p_1().child(head).into_any_element();
        }
        let busy = self.model.read(cx).busy.is_some();
        let mut ops = Vec::new();
        for (n, op) in batch.ops.iter().enumerate() {
            ops.push(self.op(n, op, batch, busy, window, cx));
        }
        let refused = !refused_subtasks(&batch.ops).is_empty() && !busy;
        let fields = refused
            .then(|| self.fields.read(cx).note(true, cx))
            .flatten();
        let url = format!("Ghi lên {}", batch.redmine_url);
        let body = v_flex()
            .px_2()
            .pb_2()
            .gap_2()
            .child(note("history-url", url, Tone::Muted, cx))
            .children(ops)
            .children(fields)
            .when_some(self.send_button(batch, cx), |body, send| {
                body.child(h_flex().child(send))
            });
        let body = enter(("batch-body", batch.id as usize), body);
        card(cx).p_1().child(head).child(body).into_any_element()
    }
}
