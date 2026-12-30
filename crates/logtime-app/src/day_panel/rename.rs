//! Renaming the task a logtime sits on: the only change the app makes to work already on Redmine.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::*;
use logtime_service::model::IssueRename;
use redmine_client::TimeEntry;

use crate::widgets::{Tone, field, note, text_box};

pub enum Event {
    Save(IssueRename),
    Cancel,
}

impl EventEmitter<Event> for RenameForm {}

pub struct RenameForm {
    /// The logtime it is open under.
    pub entry: u32,
    issue: u32,
    before: String,
    subject: Entity<InputState>,
    error: Option<&'static str>,
    _sub: Subscription,
}

impl RenameForm {
    pub fn new(entry: &TimeEntry, issue: u32, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let named = entry.issue.as_ref().and_then(|i| i.subject.clone());
        let before = named.unwrap_or_default();
        let shown = before.clone();
        let subject = cx.new(|cx| InputState::new(window, cx).default_value(shown));
        subject.update(cx, |input, cx| input.focus(window, cx));
        let sub = cx.subscribe_in(
            &subject,
            window,
            |this, input, event, window, cx| match event {
                InputEvent::Change => {
                    this.error = None;
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => {
                    let composing = input.update(cx, |input, cx| {
                        input.marked_text_range(window, cx).is_some()
                    });
                    if !composing {
                        this.save(cx);
                    }
                }
                _ => {}
            },
        );
        Self {
            entry: entry.id,
            issue,
            before,
            subject,
            error: None,
            _sub: sub,
        }
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let after = self.subject.read(cx).value().trim().to_string();
        if after.is_empty() {
            self.error = Some("Nhập tên task.");
        } else if after == self.before.trim() {
            self.error = Some("Tên chưa thay đổi.");
        } else {
            cx.emit(Event::Save(IssueRename {
                issue_id: self.issue,
                before: self.before.clone(),
                after,
            }));
        }
        cx.notify();
    }
}

impl Render for RenameForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let typed = self.subject.read(cx).value();
        let input = Input::new(&self.subject).small();
        let input = text_box("rename-subject", &self.subject, typed, input);
        let hint = "Mọi logtime của task này mang tên mới. Số giờ và ghi chú giữ nguyên.";
        let save = Button::new("rename-save")
            .primary()
            .small()
            .label("Đổi tên trên Redmine…")
            .on_click(cx.listener(|this, _, _, cx| this.save(cx)));
        let cancel = Button::new("rename-cancel")
            .ghost()
            .small()
            .label("Huỷ")
            .on_click(cx.listener(|_, _, _, cx| cx.emit(Event::Cancel)));
        v_flex()
            .gap_2()
            .child(field(format!("Tên task #{}", self.issue), input, cx))
            .child(note("rename-hint", hint, Tone::Muted, cx))
            .children(self.error.map(|e| note("rename-error", e, Tone::Bad, cx)))
            .child(h_flex().flex_wrap().gap_2().child(save).child(cancel))
    }
}
