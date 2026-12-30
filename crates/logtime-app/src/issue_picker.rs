//! Choosing an issue: a field that opens a list, narrowed by typing a number or words. It also
//! finds open issues on Redmine. Esc closes it without changing anything.

use std::time::Duration;

use gpui_kit::base::Disableable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Enter, Escape, Input, InputEvent, InputState, MoveDown, MoveUp};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, Selectable as _, Sizable as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use logtime_core::find::{matches, searchable};
use logtime_service::IssueBrief;

use crate::motion::enter;
use crate::widgets::{Tone, note, skeleton, text_box};
use crate::{model, runtime};

/// An issue was picked, or None for the row that is not an issue ("Tạo task con mới").
pub struct Picked(pub Option<IssueBrief>);

impl EventEmitter<Picked> for IssuePicker {}

pub struct IssuePicker {
    /// Prefix of every element: `{name}`, `{name}-input`, `{name}-pick-42`…
    name: SharedString,
    value: Option<IssueBrief>,
    /// Listed first.
    options: Vec<IssueBrief>,
    /// The parents logged on lately come next, and typing searches Redmine.
    remote: bool,
    /// Only issues without a parent of their own.
    parents_only: bool,
    /// A first row that is not an issue.
    extra: Option<&'static str>,
    empty: SharedString,
    pub disabled: bool,
    open: bool,
    input: Entity<InputState>,
    recent: Option<Vec<IssueBrief>>,
    found: Option<Vec<IssueBrief>>,
    error: Option<SharedString>,
    active: usize,
    field: FocusHandle,
    search: Option<Task<()>>,
    _subs: Vec<Subscription>,
}

/// "#42 Quản lý công nợ".
pub fn title(issue: &IssueBrief) -> String {
    format!("#{} {}", issue.id, issue.subject)
}

fn detail(issue: &IssueBrief) -> String {
    let parts = [&issue.tracker, &issue.status, &issue.project_name];
    let parts: Vec<&str> = parts.into_iter().map(|p| p.as_str()).collect();
    let known = parts.into_iter().filter(|p| !p.is_empty());
    known.collect::<Vec<_>>().join(" · ")
}

impl IssuePicker {
    pub fn new(name: impl Into<SharedString>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Lọc theo #id hoặc tên task"));
        let sub = cx.subscribe_in(&input, window, |this, _, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::Change) {
                this.typed(cx);
            }
        });
        Self {
            name: name.into(),
            value: None,
            options: Vec::new(),
            remote: false,
            parents_only: false,
            extra: None,
            empty: "Chưa có, bấm để chọn".into(),
            disabled: false,
            open: false,
            input,
            recent: None,
            found: None,
            error: None,
            active: 0,
            field: cx.focus_handle(),
            search: None,
            _subs: vec![sub],
        }
    }

    pub fn remote(mut self) -> Self {
        self.remote = true;
        self
    }

    pub fn parents_only(mut self) -> Self {
        self.parents_only = true;
        self
    }

    pub fn extra(mut self, label: &'static str) -> Self {
        self.extra = Some(label);
        self
    }

    /// What the field says while nothing is chosen.
    pub fn empty_text(&mut self, text: &'static str) {
        self.empty = text.into();
    }

    /// Shows what is chosen now, out of these issues.
    pub fn set(
        &mut self,
        value: Option<IssueBrief>,
        options: Vec<IssueBrief>,
        cx: &mut Context<Self>,
    ) {
        self.value = value;
        self.options = options;
        cx.notify();
    }

    fn text(&self, cx: &App) -> String {
        self.input.read(cx).value().trim().to_string()
    }

    fn show(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open = true;
        self.error = None;
        self.found = None;
        self.input.update(cx, |input, cx| {
            input.set_value("", window, cx);
            input.focus(window, cx);
        });
        self.start(cx);
        if self.remote && self.recent.is_none() {
            let service = model::service(cx);
            cx.spawn(async move |picker, cx| {
                let answer = runtime::run(async move { service.recent_parents().await }).await;
                let _ = picker.update(cx, |picker, cx| {
                    match answer {
                        Ok(list) => picker.recent = Some(list),
                        Err(failure) => {
                            picker.recent = Some(Vec::new());
                            picker.error = Some(failure.message.into());
                        }
                    }
                    picker.start(cx);
                });
            })
            .detach();
        }
        cx.notify();
    }

    fn hide(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open = false;
        self.search = None;
        self.field.focus(window, cx);
        cx.notify();
    }

    /// Starts on the current value, or on the first row once something is typed.
    fn start(&mut self, cx: &mut Context<Self>) {
        let current = self.value.as_ref().map(|v| v.id);
        let rows = self.rows(cx);
        let at = rows
            .iter()
            .position(|r| r.as_ref().map(|i| i.id) == current);
        self.active = if self.text(cx).is_empty() {
            at.unwrap_or(0)
        } else {
            0
        };
        cx.notify();
    }

    fn typed(&mut self, cx: &mut Context<Self>) {
        self.found = None;
        self.error = None;
        self.search = None;
        self.start(cx);
        let query = self.text(cx);
        if !self.open || !self.remote || !searchable(&query) {
            return;
        }
        let service = model::service(cx);
        // A newer query drops this task, and its answer with it.
        self.search = Some(cx.spawn(async move |picker, cx| {
            let pause = Duration::from_millis(300);
            cx.background_executor().timer(pause).await;
            let answer = runtime::run(async move { service.search_issues(&query).await }).await;
            let _ = picker.update(cx, |picker, cx| {
                match answer {
                    Ok(list) => picker.found = Some(list),
                    Err(failure) => picker.error = Some(failure.message.into()),
                }
                cx.notify();
            });
        }));
    }

    /// The listed issues that fit what is typed, each once.
    fn listed(&self, cx: &App) -> Vec<IssueBrief> {
        let text = self.text(cx);
        let mut listed: Vec<IssueBrief> = Vec::new();
        for issue in self.options.iter().chain(self.recent.iter().flatten()) {
            let words = format!("{} {}", issue.subject, issue.project_name);
            if self.fits(issue)
                && (text.is_empty() || matches(issue.id, &words, &text))
                && !listed.iter().any(|i| i.id == issue.id)
            {
                listed.push(issue.clone());
            }
        }
        listed
    }

    fn fits(&self, issue: &IssueBrief) -> bool {
        !self.parents_only || issue.parent_id.is_none()
    }

    /// Every row in order, for the arrow keys; None is the extra row.
    fn rows(&self, cx: &App) -> Vec<Option<IssueBrief>> {
        let extra = self.extra.filter(|_| self.text(cx).is_empty());
        let listed = self.listed(cx);
        let found = self.found.iter().flatten();
        let more: Vec<_> = found
            .filter(|i| self.fits(i) && !listed.iter().any(|l| l.id == i.id))
            .cloned()
            .collect();
        let issues = listed.into_iter().chain(more).map(Some);
        extra.map(|_| None).into_iter().chain(issues).collect()
    }

    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let count = self.rows(cx).len() as isize;
        if count > 0 {
            self.active = (self.active as isize + by).rem_euclid(count) as usize;
            cx.notify();
        }
    }

    fn pick(&mut self, row: Option<IssueBrief>, window: &mut Window, cx: &mut Context<Self>) {
        self.value = row.clone();
        self.hide(window, cx);
        cx.emit(Picked(row));
    }

    fn pick_active(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let composing = self.input.update(cx, |input, cx| {
            input.marked_text_range(window, cx).is_some()
        });
        if let Some(row) = self.rows(cx).get(self.active).cloned()
            && !composing
        {
            self.pick(row, window, cx);
        }
    }

    fn closed(&self, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let (label, missing) = match (&self.value, self.extra) {
            (Some(issue), _) => (title(issue), false),
            (None, Some(extra)) if !self.disabled => (extra.to_string(), false),
            (None, _) => (self.empty.to_string(), true),
        };
        let project = self.value.as_ref().map(|i| i.project_name.clone());
        Button::new(self.name.clone())
            .small()
            .w_full()
            .accessibility_label(label.clone())
            .disabled(self.disabled)
            .track_focus(&self.field)
            .child(
                h_flex()
                    .w_full()
                    .min_w_0()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .when(missing, |d| d.text_color(muted))
                            .child(label),
                    )
                    .children(project.map(|p| div().text_xs().text_color(muted).child(p)))
                    .child(Icon::new(IconName::ChevronDown).xsmall()),
            )
            .on_click(cx.listener(|this, _, window, cx| this.show(window, cx)))
            .into_any_element()
    }

    fn option(&self, index: usize, row: &Option<IssueBrief>, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let id = match row {
            Some(issue) => format!("{}-pick-{}", self.name, issue.id),
            None => format!("{}-new", self.name),
        };
        let label = match row {
            Some(issue) => title(issue),
            None => self.extra.unwrap_or_default().to_string(),
        };
        let picked = row.clone();
        Button::new(SharedString::from(id))
            .ghost()
            .small()
            .w_full()
            .h_auto()
            .py_1()
            .accessibility_label(label.clone())
            .selected(index == self.active)
            .child(
                v_flex()
                    .w_full()
                    .min_w_0()
                    .items_start()
                    .child(div().w_full().truncate().child(label))
                    .children(row.as_ref().map(|issue| {
                        div()
                            .w_full()
                            .truncate()
                            .text_xs()
                            .text_color(muted)
                            .child(detail(issue))
                    })),
            )
            .on_click(cx.listener(move |this, _, window, cx| this.pick(picked.clone(), window, cx)))
            .into_any_element()
    }

    fn list(&self, cx: &mut Context<Self>) -> AnyElement {
        let text = self.text(cx);
        let rows = self.rows(cx);
        let options: Vec<_> = rows
            .iter()
            .enumerate()
            .map(|(n, row)| self.option(n, row, cx))
            .collect();
        let waiting = self.remote && self.recent.is_none();
        let searching =
            self.remote && searchable(&text) && self.found.is_none() && self.error.is_none();
        let nothing = options.is_empty() && !waiting && !searching && self.error.is_none();
        let id = |part: &str| SharedString::from(format!("{}-{part}", self.name));
        let empty = if !text.is_empty() {
            "Không có task nào khớp."
        } else if self.remote {
            "Gõ #id hoặc tên task để tìm."
        } else {
            "Chưa có task nào."
        };
        v_flex()
            .p_1()
            .gap_1()
            .max_h(px(260.))
            .rounded(cx.theme().radius)
            .bg(cx.theme().popover)
            .border_1()
            .border_color(cx.theme().border)
            .overflow_y_scrollbar()
            .children(options)
            .when(waiting, |list| {
                list.child(skeleton("picker-loading", 3, cx))
            })
            .when(searching, |list| {
                let text = "Đang tìm trên Redmine…";
                list.child(note(id("searching"), text, Tone::Muted, cx))
            })
            .children(
                self.error
                    .clone()
                    .map(|e| note(id("error"), e, Tone::Bad, cx)),
            )
            .when(nothing, |list| {
                list.child(note(id("empty"), empty, Tone::Muted, cx))
            })
            .into_any_element()
    }
}

impl Render for IssuePicker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.open {
            return div().min_w_0().child(self.closed(cx));
        }
        let id = SharedString::from(format!("{}-input", self.name));
        let typed = self.input.read(cx).value();
        let field = Input::new(&self.input).small();
        v_flex()
            .min_w_0()
            .gap_1()
            .capture_action(cx.listener(|this, _: &MoveUp, _, cx| {
                cx.stop_propagation();
                this.step(-1, cx);
            }))
            .capture_action(cx.listener(|this, _: &MoveDown, _, cx| {
                cx.stop_propagation();
                this.step(1, cx);
            }))
            .capture_action(cx.listener(|this, _: &Enter, window, cx| {
                cx.stop_propagation();
                this.pick_active(window, cx);
            }))
            .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                cx.stop_propagation();
                this.hide(window, cx);
            }))
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.open = false;
                this.search = None;
                cx.notify();
            }))
            .child(text_box(id, &self.input, typed, field))
            .child(enter("list", div().child(self.list(cx))))
    }
}
