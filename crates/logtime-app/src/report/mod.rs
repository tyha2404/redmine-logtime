//! "Ghi logtime": a report in, tasks and hours out, written after the user confirms. The day panel
//! shows the same page for one day.

mod chat;
mod composer;
mod day;
mod editor;
mod hours;
mod line;
mod notes;

use std::collections::HashMap;

use chrono::NaiveDate;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::input::{InputEvent, TextareaState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::v_flex;
use gpui_kit::*;

use crate::model;
use crate::model::report::{Confirm, Report};
use crate::widgets::page_title;
use crate::write_dialog;
use crate::{AnalyzeReport, QuickMatch};

const EXAMPLE: &str = "Dạ em xin gửi báo cáo công việc tuần này ạ
1. Dự án ABC
Sửa feedback công nợ
Review Module Sự kiện

Dán một hoặc nhiều báo cáo ngày (kế hoạch tuần không được tính là đã làm), hoặc bấm “Lấy từ Google Chat”.";

const DAY_EXAMPLE: &str = "- Sửa feedback công nợ\n- Review Module Sự kiện";

pub struct ReportPage {
    model: Entity<Report>,
    text: Entity<TextareaState>,
    /// The text the box and the model last agreed on.
    shown: String,
    write_focus: FocusHandle,
    /// A run started from the keyboard: its result gets the focus.
    hands_on: bool,
    /// The line whose task is being changed.
    editing: Option<editor::Editor>,
    /// Hours boxes, by item id.
    hours: HashMap<String, hours::HoursBox>,
    /// What the last import from Google Chat did.
    note: Option<SharedString>,
    /// Reading the messages of the short days.
    filling: bool,
    /// Short days no message was found for.
    uncovered: Vec<NaiveDate>,
    _subs: Vec<Subscription>,
}

impl ReportPage {
    pub fn new(model: Entity<Report>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // A result from before may be out of date.
        model.update(cx, |m, cx| m.recheck(cx));
        let typed = model.read(cx).draft.text.clone();
        let one_day = model.read(cx).day.is_some();
        let text = cx.new(|cx| {
            TextareaState::new(window, cx)
                .rows(if one_day { 5 } else { 7 })
                .placeholder(if one_day { DAY_EXAMPLE } else { EXAMPLE })
                .default_value(typed.clone())
        });
        let shown = typed.to_string();
        let subs = vec![
            cx.observe_in(&model, window, |this, _, window, cx| {
                this.follow_model(window, cx);
                cx.notify();
            }),
            cx.subscribe(&text, |this, text, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let typed = text.read(cx).value().to_string();
                    this.shown.clone_from(&typed);
                    this.model.update(cx, |m, cx| {
                        m.draft.text = typed;
                        cx.notify();
                    });
                }
            }),
            cx.subscribe_in(&model, window, |this, _, event: &Confirm, window, cx| {
                let model = this.model.clone();
                let answered = move |batch: &_, cx: &mut App| {
                    model.update(cx, |m, cx| m.after_write(batch, cx));
                };
                write_dialog::ask(event.0.clone(), answered, window, cx);
            }),
        ];
        Self {
            model,
            text,
            shown,
            write_focus: cx.focus_handle(),
            hands_on: false,
            editing: None,
            hours: HashMap::new(),
            note: None,
            filling: false,
            uncovered: Vec::new(),
            _subs: subs,
        }
    }

    /// Nothing can be changed while a run reads the report.
    fn busy(&self, cx: &App) -> bool {
        self.filling || self.model.read(cx).running()
    }

    /// The box follows a text that was set from code; an editor goes with its result.
    fn follow_model(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let model = self.model.read(cx);
        let text = model.draft.text.clone();
        let analysed = model.draft.view().is_some();
        if !analysed {
            self.editing = None;
            self.hours.clear();
        }
        // Not compared with the box: it is ahead while a letter is being composed (Telex, VNI),
        // and setting it then would lose the letter and the caret.
        if self.shown != text {
            self.shown.clone_from(&text);
            self.text
                .update(cx, |input, cx| input.set_value(text, window, cx));
        }
        // Once there is a result, the room is for it.
        if self.model.read(cx).day.is_none() {
            let rows = if analysed { 4 } else { 7 };
            self.text.update(cx, |input, cx| input.set_rows(rows, cx));
        }
        self.follow_editor(cx);
        let model = self.model.read(cx);
        if self.hands_on && !model.running() {
            self.hands_on = false;
            let next = match model.draft.view() {
                Some(_) => self.write_focus.clone(),
                None => self.focus_handle(cx),
            };
            next.focus(window, cx);
        }
    }

    fn run_by_key(&mut self, quick: bool, cx: &mut Context<Self>) {
        self.run(quick, cx);
        self.hands_on = self.model.read(cx).running();
    }
}

impl Focusable for ReportPage {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.text.read(cx).focus_handle(cx)
    }
}

impl Render for ReportPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let settings = model::service(cx).settings();
        let composer = self.composer(&settings, cx);
        let result = self.result(&settings, window, cx);
        // On the page it stays under the list, which scrolls.
        let write = result.is_some().then(|| self.write_button(cx));
        let content = v_flex()
            .flex_grow(1.)
            .flex_shrink_0()
            .gap_3()
            .child(composer)
            .children(result);
        let one_day = self.model.read(cx).day.is_some();
        let root = v_flex()
            .gap_3()
            .on_action(cx.listener(|this, _: &AnalyzeReport, _, cx| this.run_by_key(false, cx)))
            .on_action(cx.listener(|this, _: &QuickMatch, _, cx| this.run_by_key(true, cx)));
        if one_day {
            return root.child(content).children(write).into_any_element();
        }
        root.id("page-report")
            .test_support()
            .size_full()
            .p_3()
            .child(page_title("Ghi logtime"))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(v_flex().size_full().overflow_y_scrollbar().child(content)),
            )
            .children(write)
            .into_any_element()
    }
}
