//! What Redmine answered, op by op.

use gpui_kit::base::Disableable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use logtime_service::draft::Phase;
use logtime_service::model::{Op, OpPayload, OpStatus};
use logtime_service::words;

use super::{WriteDialog, heading};
use crate::GoHistory;
use crate::field_form::refused_subtasks;
use crate::motion::enter;

/// "Đã ghi 2/3 logtime, 1 mục lỗi".
fn title(phase: &Phase) -> String {
    let ops = phase.ops();
    let count = |status| {
        let main = ops.iter().filter(|o| words::is_main(o));
        main.filter(|o| o.status == status).count()
    };
    let (done, failed) = (count(OpStatus::Done), count(OpStatus::Failed));
    let (verb, noun) = words::what(ops);
    match phase {
        Phase::Running { retry: Some(_), .. } => "Đang ghi lại phần lỗi…".into(),
        Phase::Running { .. } => "Đang ghi lên Redmine…".into(),
        _ if failed > 0 => {
            let all = ops.iter().filter(|o| words::is_main(o)).count();
            format!("Đã {verb} {done}/{all} {noun}, {failed} mục lỗi")
        }
        _ => format!("Đã {verb} {done} {noun} trên Redmine"),
    }
}

impl WriteDialog {
    fn op(&self, op: &Op, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let text = words::describe(op, self.phase.ops());
        let line = format!("{} {text}", words::mark(op.status));
        // Fields can be filled in for a sub-task Redmine refused.
        let fields = match &op.payload {
            OpPayload::CreateSubtask(s) if op.status == OpStatus::Failed => {
                let form = self.fields.clone();
                form.update(cx, |form, cx| form.row(&s.key, false, window, cx))
            }
            _ => None,
        };
        let danger = cx.theme().danger;
        // A line lights up again when Redmine has answered for it.
        let line = enter((words::mark(op.status), op.id as usize), div().child(line));
        v_flex()
            .gap_1()
            .text_sm()
            .child(line)
            .children(op.error.clone().map(|e| div().text_color(danger).child(e)))
            .children(fields)
            .into_any_element()
    }

    pub(super) fn result_body(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ops = self.phase.ops().to_vec();
        let rows: Vec<_> = ops.iter().map(|op| self.op(op, window, cx)).collect();
        let done = matches!(self.phase, Phase::Done(_));
        let failed = done && ops.iter().any(|o| o.status == OpStatus::Failed);
        let form = self.fields.read(cx);
        let refused = done && !refused_subtasks(&ops).is_empty();
        let note = refused.then(|| form.note(true, cx)).flatten();
        let unsettled = form.unsettled();
        let muted = cx.theme().muted_foreground;
        v_flex()
            .gap_3()
            .child(heading(title(&self.phase)))
            .when(failed, |body| {
                let text = "Sửa nguyên nhân bên dưới rồi bấm Thử lại, hoặc đóng để chỉnh lại.";
                body.child(div().text_sm().child(text))
            })
            .child(
                v_flex()
                    .max_h(px(280.))
                    .overflow_y_scrollbar()
                    .gap_1()
                    .children(rows),
            )
            .when(ops.is_empty(), |body| {
                body.child(div().text_color(muted).child("Đang bắt đầu…"))
            })
            .children(note)
            .when(done, |body| {
                let retry = failed.then(|| {
                    Button::new("write-retry")
                        .label("Thử lại phần lỗi")
                        .disabled(unsettled)
                        .on_click(cx.listener(|this, _, _, cx| this.send(cx)))
                });
                let history = Button::new("write-history")
                    .ghost()
                    .label("Xem lịch sử ghi")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.close(window, cx);
                        cx.dispatch_action(&GoHistory);
                    }));
                let close = Button::new("write-close")
                    .primary()
                    .label("Đóng")
                    .on_click(cx.listener(|this, _, window, cx| this.close(window, cx)));
                body.child(
                    h_flex()
                        .justify_end()
                        .flex_wrap()
                        .gap_2()
                        .child(history)
                        .children(retry)
                        .child(close),
                )
            })
            .into_any_element()
    }
}
