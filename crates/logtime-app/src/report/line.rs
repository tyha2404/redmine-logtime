//! One line of a day: tick, what it is, where it is logged and its hours.

use gpui_kit::base::{Disableable as _, TestSupportExt as _};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::Input;
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::*;
use logtime_service::ReportTask;
use logtime_service::draft::{Choice, DayView, Row, hours_text, subject_of};

use super::ReportPage;
use crate::issue_picker::title;
use crate::widgets::{Tone, note, text_box};
use crate::{fmt, model};

pub struct Line {
    row: Row,
    title: String,
    /// The task whose choices can be changed from this line.
    task: Option<String>,
    /// Where it is logged, or what kind of line it is.
    target: String,
    /// How sure the agent was of the parent, while that is still the one chosen.
    confidence: Option<(String, Tone)>,
    problem: Option<String>,
    /// A day off takes the hours the report says: they are not typed here.
    fixed_hours: bool,
}

/// `parent_reason` of a task settled from the remembered choices.
const REMEMBERED: &str = "Lần trước bạn đã chọn task này.";

fn confidence(task: &ReportTask, choice: &Choice) -> Option<(String, Tone)> {
    let parent = choice.parent.as_ref()?;
    if task.parent_issue_id != Some(parent.id) {
        return None;
    }
    if task.parent_reason == REMEMBERED {
        return Some(("Đã nhớ".into(), Tone::Good));
    }
    let percent = (task.parent_confidence * 100.0).round() as i64;
    let tone = match percent {
        80.. => Tone::Good,
        60.. => Tone::Muted,
        _ => Tone::Warn,
    };
    Some((format!("{percent}%"), tone))
}

/// "#42 Quản lý công nợ › Mới: Sửa feedback".
fn target(choice: &Choice) -> String {
    let Some(parent) = &choice.parent else {
        return "Chưa có task cha, bấm để chọn".into();
    };
    let sub = match (&choice.subtask, choice.subject.trim()) {
        (Some(sub), _) => title(sub),
        (None, "") => "Mới: chưa đặt tên".into(),
        (None, name) => format!("Mới: {name}"),
    };
    format!("{} › {sub}", title(parent))
}

impl ReportPage {
    pub(super) fn lines(&self, day: &DayView, cx: &App) -> Vec<Line> {
        let report = self.model.read(cx);
        let draft = &report.draft;
        let Some(view) = draft.view() else {
            return Vec::new();
        };
        let plain = |row: Row, title: String, target: String| Line {
            row,
            title,
            task: None,
            target,
            confidence: None,
            problem: None,
            fixed_hours: false,
        };
        let mut lines = Vec::new();
        let types = model::service(cx).settings().leave_types;
        for leave in draft.leave_rows() {
            let named = types.iter().find(|t| Some(&t.key) == leave.kind.as_ref());
            let title = named.or_else(|| types.first()).map(|t| t.label.clone());
            let title = title.unwrap_or_else(|| "Nghỉ phép".into());
            lines.push(Line {
                fixed_hours: true,
                ..plain(leave.row, title, String::new())
            });
        }
        for r in draft.recurring_rows() {
            let subject = subject_of(&r.entry.label);
            let title = match r.entry.comments.trim() {
                "" => subject,
                comment => comment,
            };
            let target = format!("Lặp lại · #{} {subject}", r.entry.issue_id);
            lines.push(plain(r.row, title.to_string(), target));
        }
        for t in &view.tasks {
            let key = &t.task.key;
            let Some(choice) = draft.choice(key) else {
                continue;
            };
            let used = choice
                .activity
                .or(model::service(cx).settings().default_activity_id);
            let activity = report.activities.iter().find(|a| Some(a.id) == used);
            let activity = activity.map(|a| format!(" · {}", a.name));
            let target = format!("{}{}", target(choice), activity.unwrap_or_default());
            let rows = draft.rows(key);
            let days = match rows.len() {
                0 | 1 => String::new(),
                n => format!(" ({n} ngày)"),
            };
            let problems = t.problems.join(" ");
            for row in rows {
                lines.push(Line {
                    task: Some(key.clone()),
                    confidence: confidence(&t.task, choice),
                    problem: Some(problems.clone()).filter(|p| !p.is_empty()),
                    ..plain(row, format!("{}{days}", t.task.text), target.clone())
                });
            }
        }
        lines.retain(|l| l.row.date == day.date);
        lines
    }

    fn tick(&self, line: &Line, locked: bool, cx: &mut Context<Self>) -> AnyElement {
        let item = line.row.id.clone();
        let day = fmt::day_short(line.row.date);
        Checkbox::new(SharedString::from(format!("tick-{item}")))
            .accessibility_label(format!("Ghi “{}” ngày {day}", line.title))
            .checked(line.row.on || line.row.written)
            .disabled(locked)
            .on_click(cx.listener(move |this, on: &bool, _, cx| {
                let ids = vec![item.clone()];
                this.model
                    .update(cx, |m, cx| m.edit(|d| d.set_on(&ids, *on), cx));
            }))
            .into_any_element()
    }

    fn hours_cell(
        &mut self,
        line: &Line,
        busy: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let row = &line.row;
        if row.written {
            let done = format!("✓ {}", hours_text(row.hours));
            return div().child(done).into_any_element();
        }
        if line.fixed_hours {
            return div().child(hours_text(row.hours)).into_any_element();
        }
        let input = self.hours_box(&row.id, row.hours, window, cx);
        let typed = input.read(cx).value();
        let field = Input::new(&input).small().w(px(64.));
        let id = SharedString::from(format!("hours-{}", row.id));
        text_box(id, &input, typed, field.disabled(!row.on || busy)).into_any_element()
    }

    pub(super) fn line(
        &mut self,
        line: Line,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let busy = self.busy(cx);
        let id = line.row.id.clone();
        let locked = line.row.written || busy;
        let tick = self.tick(&line, locked, cx);
        let hours = self.hours_cell(&line, busy, window, cx);
        let part = |name: &str| SharedString::from(format!("{name}-{id}"));
        let target = match line.task.clone() {
            Some(task) => {
                let opened = id.clone();
                Button::new(part("task"))
                    .ghost()
                    .xsmall()
                    .max_w_full()
                    .accessibility_label(line.target.clone())
                    .disabled(locked)
                    .child(div().min_w_0().truncate().child(line.target))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_editor(opened.clone(), task.clone(), window, cx);
                    }))
                    .into_any_element()
            }
            None => note(part("target"), line.target, Tone::Muted, cx).into_any_element(),
        };
        let confidence = line
            .confidence
            .map(|(text, tone)| note(part("conf"), text, tone, cx));
        let problem = line
            .problem
            .map(|text| note(part("problem"), text, Tone::Warn, cx));
        let fields = line.task.as_ref().filter(|_| !line.row.written);
        let fields = fields.and_then(|task| {
            let form = self.model.read(cx).fields.clone();
            let off = !line.row.on || busy;
            form.update(cx, |form, cx| form.row(task, off, window, cx))
        });
        let open = self.editing.as_ref().is_some_and(|e| e.line == id);
        let editor = open.then(|| self.editor(cx)).flatten();
        let what = v_flex()
            .flex_1()
            .min_w_0()
            .gap_1()
            .child(
                div()
                    .text_sm()
                    .overflow_hidden()
                    .text_ellipsis()
                    .line_clamp(2)
                    .child(line.title),
            )
            .child(
                h_flex()
                    .min_w_0()
                    .gap_2()
                    .child(div().min_w_0().child(target))
                    .children(confidence.map(|c| div().flex_shrink_0().child(c))),
            )
            // Two rows of one task would hold the same element otherwise.
            .children(fields.map(|f| div().id(part("needs")).child(f)))
            .children(problem);
        v_flex()
            .id(part("line"))
            .test_support()
            .gap_1()
            .child(
                h_flex()
                    .gap_2()
                    .items_start()
                    .child(tick)
                    .child(what)
                    .child(hours),
            )
            .children(editor)
            .into_any_element()
    }
}
