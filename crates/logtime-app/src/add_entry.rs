//! Logging by hand: on an issue, or on a new sub-task of one.

use chrono::NaiveDate;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use logtime_service::draft::{Entry, hours_text};
use logtime_service::model::WritePlan;
use redmine_client::{Activity, Tracker};

use crate::issue_picker::{IssuePicker, Picked};
use crate::widgets::{Choice, Tone, field, note, tabs, text_box};
use crate::{model, runtime};

pub enum Event {
    /// The form is right: confirm this write.
    Submit(WritePlan),
    Cancel,
}

impl EventEmitter<Event> for EntryForm {}

pub struct EntryForm {
    date: NaiveDate,
    pub free: f64,
    pub entry: Entry,
    issue: Entity<IssuePicker>,
    subject: Entity<InputState>,
    hours: Entity<InputState>,
    comments: Entity<InputState>,
    activities: Vec<Activity>,
    trackers: Vec<Tracker>,
    /// What is wrong with the form, until it changes.
    error: Option<SharedString>,
    /// The lists could not be read.
    lists_error: Option<SharedString>,
    _subs: Vec<Subscription>,
}

impl EntryForm {
    /// The form of `date`, which has `free` hours left, filled in as `entry`.
    pub fn new(
        date: NaiveDate,
        free: f64,
        entry: Entry,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let issue = cx.new(|cx| IssuePicker::new("entry-issue", window, cx).remote());
        issue.update(cx, |picker, cx| {
            picker.set(entry.issue.clone(), Vec::new(), cx);
        });
        let mut boxed = |hint: &'static str, value: &str| {
            let value = value.to_string();
            cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(hint)
                    .default_value(value)
            })
        };
        let subject = boxed("Sửa feedback công nợ", &entry.subject);
        let hours = boxed("8", &entry.hours);
        let comments = boxed("Việc đã làm", &entry.comments);
        let mut subs = vec![cx.subscribe(&issue, |this, _, event: &Picked, cx| {
            this.change(|entry| entry.issue = event.0.clone(), cx);
        })];
        type Set = fn(&mut Entry, String);
        let boxes: [(&Entity<InputState>, Set); 3] = [
            (&subject, |entry, text| entry.subject = text),
            (&hours, |entry, text| entry.hours = text),
            (&comments, |entry, text| entry.comments = text),
        ];
        for (input, set) in boxes {
            let sub = cx.subscribe_in(input, window, move |this, input, event, window, cx| {
                match event {
                    InputEvent::Change => {
                        let text = input.read(cx).value().to_string();
                        this.change(|entry| set(entry, text), cx);
                    }
                    InputEvent::PressEnter { .. } => {
                        // While a letter is being composed, Enter only ends the letter.
                        let composing = input.update(cx, |input, cx| {
                            input.marked_text_range(window, cx).is_some()
                        });
                        if !composing {
                            this.submit(cx);
                        }
                    }
                    _ => {}
                }
            });
            subs.push(sub);
        }
        let mut form = Self {
            date,
            free,
            entry,
            issue,
            subject,
            hours,
            comments,
            activities: Vec::new(),
            trackers: Vec::new(),
            error: None,
            lists_error: None,
            _subs: subs,
        };
        form.read_lists(cx);
        form
    }

    fn read_lists(&mut self, cx: &mut Context<Self>) {
        self.lists_error = None;
        let service = model::service(cx);
        cx.spawn(async move |form, cx| {
            let answer = runtime::run(async move {
                Ok((service.work_activities().await?, service.trackers().await?))
            })
            .await;
            let _ = form.update(cx, |form, cx| {
                match answer {
                    Ok((activities, trackers)) => {
                        form.activities = activities;
                        form.trackers = trackers;
                    }
                    Err(failure) => form.lists_error = Some(failure.message.into()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn change(&mut self, change: impl FnOnce(&mut Entry), cx: &mut Context<Self>) {
        change(&mut self.entry);
        self.error = None;
        cx.notify();
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        match self.entry.write_plan(self.date) {
            Ok(plan) => cx.emit(Event::Submit(plan)),
            Err(wrong) => self.error = Some(wrong.into()),
        }
        cx.notify();
    }

    fn list(
        &self,
        id: &'static str,
        empty: &'static str,
        items: Vec<(u32, String)>,
        chosen: Option<u32>,
        set: fn(&mut Entry, u32),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let at = items.iter().position(|(id, _)| Some(*id) == chosen);
        let ids: Vec<u32> = items.iter().map(|(id, _)| *id).collect();
        let names: Vec<String> = items.into_iter().map(|(_, name)| name).collect();
        let form = cx.entity();
        let nothing = ids.is_empty();
        Choice::new(id, names, at, move |n, _, cx| {
            form.update(cx, |form, cx| {
                form.change(|entry| set(entry, ids[n]), cx);
            });
        })
        .empty(empty)
        .disabled(nothing)
        .into_any_element()
    }

    fn text(&self, id: &'static str, input: &Entity<InputState>, cx: &App) -> AnyElement {
        let typed = input.read(cx).value();
        text_box(id, input, typed, Input::new(input).small()).into_any_element()
    }
}

impl Render for EntryForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let new = self.entry.new_subtask;
        let form = cx.entity();
        let kinds = [
            ("entry-existing", "Issue có sẵn"),
            ("entry-subtask", "Tạo task con"),
        ];
        let kinds = tabs(&kinds, usize::from(new), move |n, _, cx| {
            form.update(cx, |form, cx| {
                form.change(|entry| entry.new_subtask = n == 1, cx);
            });
        });
        let activities = self.activities.iter().map(|a| (a.id, a.name.clone()));
        let activity = self.list(
            "entry-activity",
            "Chọn hoạt động",
            activities.collect(),
            self.entry.activity,
            |entry, id| entry.activity = Some(id),
            cx,
        );
        let trackers = self.trackers.iter().map(|t| (t.id, t.name.clone()));
        let tracker = self.list(
            "entry-tracker",
            "Chọn tracker",
            trackers.collect(),
            self.entry.tracker,
            |entry, id| entry.tracker = Some(id),
            cx,
        );
        let hours = match self.free > 0.0 {
            true => format!("Số giờ (còn trống {})", hours_text(self.free)),
            false => "Số giờ".into(),
        };
        let issue = if new { "Issue cha" } else { "Issue" };
        let lists_error = self.lists_error.clone().map(|e| {
            let retry = Button::new("entry-lists-retry")
                .small()
                .label("Thử lại")
                .on_click(cx.listener(|this, _, _, cx| this.read_lists(cx)));
            v_flex()
                .gap_1()
                .child(note("entry-lists-error", e, Tone::Bad, cx))
                .child(h_flex().child(retry))
        });
        v_flex()
            .gap_2()
            .child(kinds)
            .child(field(issue, self.issue.clone(), cx))
            .when(new, |body| {
                let subject = self.text("entry-subject", &self.subject, cx);
                body.child(field("Tên task con", subject, cx)).child(field(
                    "Tracker",
                    h_flex().child(tracker),
                    cx,
                ))
            })
            .child(field(hours, self.text("entry-hours", &self.hours, cx), cx))
            .child(field("Hoạt động", activity, cx))
            .child(field(
                "Ghi chú",
                self.text("entry-comments", &self.comments, cx),
                cx,
            ))
            .children(lists_error)
            .children(
                self.error
                    .clone()
                    .map(|e| note("entry-error", e, Tone::Bad, cx)),
            )
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        Button::new("entry-submit")
                            .primary()
                            .small()
                            .label("Ghi lên Redmine…")
                            .on_click(cx.listener(|this, _, _, cx| this.submit(cx))),
                    )
                    .child(
                        Button::new("entry-cancel")
                            .ghost()
                            .small()
                            .label("Huỷ")
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(Event::Cancel))),
                    ),
            )
    }
}
