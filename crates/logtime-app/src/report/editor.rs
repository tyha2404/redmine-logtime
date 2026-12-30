//! Changing a task: its parent, its sub-task and its activity, for every day of it.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::ReportPage;
use crate::issue_picker::{IssuePicker, Picked};
use crate::model;
use crate::motion::enter;
use crate::widgets::{Choice, Tone, field, note, text_box};

pub struct Editor {
    /// The line it is open under.
    pub line: String,
    task: String,
    parent: Entity<IssuePicker>,
    sub: Entity<IssuePicker>,
    subject: Entity<InputState>,
    _subs: Vec<Subscription>,
}

impl ReportPage {
    /// Opens the editor of `task` under `line`, or closes it.
    pub(super) fn open_editor(
        &mut self,
        line: String,
        task: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.notify();
        if self.editing.take().is_some_and(|e| e.line == line) {
            return;
        }
        let parent = cx.new(|cx| {
            IssuePicker::new("parent", window, cx)
                .remote()
                .parents_only()
        });
        let sub = cx.new(|cx| IssuePicker::new("sub", window, cx).extra("Tạo task con mới"));
        let draft = &self.model.read(cx).draft;
        let named = draft.choice(&task).map(|c| c.subject.clone());
        let subject = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Tên task con mới")
                .default_value(named.unwrap_or_default())
        });
        let key = task.clone();
        let picked_parent = cx.subscribe(&parent, move |this, _, event: &Picked, cx| {
            if let Some(issue) = event.0.clone() {
                this.model
                    .update(cx, |m, cx| m.edit(|d| d.set_parent(&key, issue), cx));
            }
        });
        let key = task.clone();
        let picked_sub = cx.subscribe(&sub, move |this, _, event: &Picked, cx| {
            let issue = event.0.clone();
            this.model
                .update(cx, |m, cx| m.edit(|d| d.set_subtask(&key, issue), cx));
        });
        let key = task.clone();
        let renamed = cx.subscribe(&subject, move |this, input, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                let name = input.read(cx).value().to_string();
                this.model
                    .update(cx, |m, cx| m.edit(|d| d.set_subject(&key, &name), cx));
            }
        });
        self.editing = Some(Editor {
            line,
            task,
            parent,
            sub,
            subject,
            _subs: vec![picked_parent, picked_sub, renamed],
        });
        self.follow_editor(cx);
    }

    /// Keeps the open pickers on what the draft says.
    pub(super) fn follow_editor(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = &self.editing else {
            return;
        };
        let report = self.model.read(cx);
        let Some(choice) = report.draft.choice(&editor.task).cloned() else {
            return;
        };
        let (parents, subtasks) = (report.parents(), report.subtasks(&editor.task));
        let locked = choice.parent.is_none();
        editor.parent.update(cx, |picker, cx| {
            picker.set(choice.parent, parents, cx);
        });
        editor.sub.update(cx, |picker, cx| {
            picker.disabled = locked;
            picker.empty_text(if locked {
                "Chọn task cha trước"
            } else {
                "Chưa có, bấm để chọn"
            });
            picker.set(choice.subtask, subtasks, cx);
        });
    }

    fn activity(&self, task: &str, cx: &mut Context<Self>) -> AnyElement {
        let report = self.model.read(cx);
        let default = model::service(cx).settings().default_activity_id;
        let default = report.activities.iter().find(|a| Some(a.id) == default);
        let first = match default {
            Some(activity) => format!("Mặc định ({})", activity.name),
            None => "Mặc định của Redmine".into(),
        };
        let names = report.activities.iter().map(|a| a.name.clone());
        let ids: Vec<u32> = report.activities.iter().map(|a| a.id).collect();
        let current = report.draft.choice(task).and_then(|c| c.activity);
        let chosen = current.map_or(Some(0), |id| {
            ids.iter().position(|known| *known == id).map(|n| n + 1)
        });
        let options: Vec<String> = std::iter::once(first).chain(names).collect();
        let (model, task) = (self.model.clone(), task.to_string());
        Choice::new("activity", options, chosen, move |n, _, cx| {
            let activity = n.checked_sub(1).map(|n| ids[n]);
            model.update(cx, |m, cx| {
                m.edit(|d| d.set_activity(&task, activity), cx);
            });
        })
        .into_any_element()
    }

    pub(super) fn editor(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let editor = self.editing.as_ref()?;
        let draft = &self.model.read(cx).draft;
        let (view, choice) = (draft.task(&editor.task)?, draft.choice(&editor.task)?);
        let days = draft.rows(&editor.task).len();
        let every = format!("Áp dụng cho “{}” ở cả {days} ngày.", view.task.text);
        let found = choice.parent.as_ref().map(|p| p.id) == view.task.parent_issue_id;
        let reason = view.task.parent_reason.clone();
        let reason = Some(reason).filter(|r| found && !r.is_empty());
        let named = editor.subject.read(cx).value();
        let new = choice.subtask.is_none().then(|| {
            let input = Input::new(&editor.subject).small();
            text_box("sub-subject", &editor.subject, named, input)
        });
        let sub = v_flex().gap_1().child(editor.sub.clone()).children(new);
        let parent = v_flex()
            .gap_1()
            .child(editor.parent.clone())
            .children(reason.map(|r| note("parent-reason", r, Tone::Muted, cx)));
        let done = Button::new("editor-done")
            .small()
            .label("Xong")
            .on_click(cx.listener(|this, _, _, cx| {
                this.editing = None;
                cx.notify();
            }));
        let form = v_flex()
            .id(SharedString::from(format!("editor-{}", editor.line)))
            .test_support()
            .gap_2()
            .pl_6()
            .when(days > 1, |form| {
                form.child(note("editor-days", every, Tone::Muted, cx))
            })
            .child(
                h_flex()
                    .items_start()
                    .flex_wrap()
                    .gap_2()
                    .child(field("Task cha", parent, cx).flex_1().min_w(px(200.)))
                    .child(field("Task con", sub, cx).flex_1().min_w(px(200.)))
                    .child(
                        field("Hoạt động", self.activity(&editor.task, cx), cx)
                            .flex_1()
                            .min_w(px(160.)),
                    ),
            )
            .child(h_flex().child(done));
        Some(enter("editor", form))
    }
}
