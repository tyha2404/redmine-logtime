//! Asking for leave: a new issue under HR's parent for the month, with the hours on it.

use chrono::{Datelike as _, NaiveDate};
use gpui_kit::base::Disableable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::*;
use logtime_core::leave::{self, Span, days_of, leave_year, why_not};
use logtime_core::{LeaveType, Settings};
use logtime_service::LeaveParent;
use logtime_service::draft::hours_text;
use logtime_service::model::WritePlan;

use crate::OpenLeaveSettings;
use crate::model::leave::Leave;
use crate::widgets::{Tone, field, note, segmented, text_box};
use crate::{fmt, model, runtime};

pub enum Event {
    /// Confirm this write.
    Submit(WritePlan),
    Cancel,
}

impl EventEmitter<Event> for LeaveForm {}

/// What the user chose and wrote.
#[derive(Clone, Default)]
pub struct Typed {
    kind: String,
    span: usize,
    /// None while the subject follows the choices.
    subject: Option<String>,
}

const SPANS: [(Span, &str); 3] = [
    (Span::Full, "Cả ngày"),
    (Span::Morning, "Buổi sáng"),
    (Span::Afternoon, "Buổi chiều"),
];

pub struct LeaveForm {
    date: NaiveDate,
    book: Entity<Leave>,
    /// The chosen kind, by key.
    kind: String,
    span: usize,
    subject: Entity<InputState>,
    /// The user wrote the subject: it no longer follows the choices.
    typed: bool,
    /// This month's parent, or why there is none; None while it is looked up.
    parent: Option<Result<LeaveParent, SharedString>>,
    preparing: bool,
    error: Option<SharedString>,
    /// Only the answer to the newest lookup is kept.
    asked: u64,
    _subs: Vec<Subscription>,
}

/// "Nghỉ phép năm" → "Phép năm", where the context already says it is leave.
fn short_label(label: &str) -> String {
    let short = label.strip_prefix("Nghỉ ").unwrap_or(label);
    let mut letters = short.chars();
    let first = letters.next().map(|c| c.to_uppercase().to_string());
    format!("{}{}", first.unwrap_or_default(), letters.as_str())
}

/// A way to the leave settings, under what is missing there.
pub fn missing_settings(id: &'static str, text: &'static str, cx: &App) -> AnyElement {
    let open = Button::new("leave-open-settings")
        .small()
        .label("Mở cài đặt")
        .on_click(|_, _, cx| cx.dispatch_action(&OpenLeaveSettings));
    v_flex()
        .gap_2()
        .child(note(id, text, Tone::Muted, cx))
        .child(h_flex().child(open))
        .into_any_element()
}

impl LeaveForm {
    pub fn new(
        date: NaiveDate,
        book: Entity<Leave>,
        typed: Option<Typed>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        book.update(cx, |book, cx| book.need(date.year(), cx));
        let typed = typed.unwrap_or_default();
        let (kind, span, written) = (typed.kind, typed.span, typed.subject);
        let subject = cx.new(|cx| {
            InputState::new(window, cx).default_value(written.clone().unwrap_or_default())
        });
        let subs = vec![
            cx.observe(&book, |_, _, cx| cx.notify()),
            cx.subscribe(&subject, |this, input, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    // Set by the form itself, or by the user.
                    this.typed = input.read(cx).value() != this.usual_subject(cx).as_str();
                    cx.notify();
                }
            }),
            cx.observe_global_in::<model::SettingsSaved>(window, |this, window, cx| {
                this.follow(window, cx);
            }),
        ];
        let mut form = Self {
            date,
            book,
            kind,
            span,
            typed: written.is_some(),
            subject,
            parent: None,
            preparing: false,
            error: None,
            asked: 0,
            _subs: subs,
        };
        form.follow(window, cx);
        form
    }

    pub fn typed(&self, cx: &App) -> Typed {
        let subject = self.subject.read(cx).value().to_string();
        Typed {
            kind: self.kind.clone(),
            span: self.span,
            subject: self.typed.then_some(subject),
        }
    }

    fn chosen(&self, settings: &Settings) -> Option<LeaveType> {
        let mut kinds = settings.leave_types.iter();
        let chosen = kinds.find(|k| k.key == self.kind);
        chosen.or(settings.leave_types.first()).cloned()
    }

    fn span(&self) -> Span {
        SPANS[self.span].0
    }

    fn usual_subject(&self, cx: &App) -> String {
        let settings = model::service(cx).settings();
        let kind = self.chosen(&settings);
        kind.map_or_else(String::new, |kind| {
            leave::subject(&settings.leave_name, &kind.verb, self.date, self.span())
        })
    }

    /// Brings the subject and the parent in line with the choices.
    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.typed {
            let usual = self.usual_subject(cx);
            self.subject
                .update(cx, |input, cx| input.set_value(usual, window, cx));
        }
        self.find_parent(cx);
        cx.notify();
    }

    fn find_parent(&mut self, cx: &mut Context<Self>) {
        let service = model::service(cx);
        let Some(kind) = self.chosen(&service.settings()) else {
            return;
        };
        self.asked += 1;
        self.parent = None;
        self.error = None;
        let (asked, date) = (self.asked, self.date);
        cx.spawn(async move |form, cx| {
            let answer =
                runtime::run(async move { service.leave_parent(kind.project_id, date).await });
            let answer = answer.await;
            let _ = form.update(cx, |form, cx| {
                if form.asked == asked {
                    form.parent = Some(answer.map_err(|failure| failure.message.into()));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        let service = model::service(cx);
        let Some(kind) = self.chosen(&service.settings()).filter(|_| !self.preparing) else {
            return;
        };
        self.preparing = true;
        self.error = None;
        cx.notify();
        let (date, span) = (self.date, self.span());
        let subject = self.subject.read(cx).value().to_string();
        cx.spawn(async move |form, cx| {
            let answer =
                runtime::run(
                    async move { service.leave_plan(&kind.key, date, span, &subject).await },
                )
                .await;
            let _ = form.update(cx, |form, cx| {
                form.preparing = false;
                match answer {
                    Ok(plan) => cx.emit(Event::Submit(plan)),
                    Err(failure) => form.error = Some(failure.message.into()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Days left this year once this one is taken.
    fn balance(&self, settings: &Settings, kind: &LeaveType, cx: &App) -> Option<AnyElement> {
        let year = self.date.year();
        let entries = self.book.read(cx).year(year)?.entries.as_ref()?;
        let balances = leave_year(settings, year, entries).balances;
        let balance = balances.iter().find(|b| b.kind.key == kind.key)?;
        let (all, left) = (balance.allowance?, balance.left()?);
        let quota = settings.hours_per_day;
        let after = left - days_of(self.span().hours(quota), quota);
        let (label, days) = (&kind.label, fmt::days);
        let (text, tone) = if after < 0.0 {
            let (left, over) = (days(left.max(0.0)), days(-after));
            let text =
                format!("{label} {year} còn {left} ngày; thêm ngày này sẽ vượt {over} ngày.");
            (text, Tone::Warn)
        } else {
            let (left, all) = (days(left), days(all));
            (
                format!("{label} {year} còn {left} trên {all} ngày."),
                Tone::Muted,
            )
        };
        Some(note("leave-balance", text, tone, cx).into_any_element())
    }

    fn parent_line(&self, cx: &mut Context<Self>) -> AnyElement {
        let (text, tone): (SharedString, _) = match &self.parent {
            None => ("Đang tìm task cha của tháng…".into(), Tone::Muted),
            Some(Ok(parent)) => {
                let (id, subject, project) = (parent.id, &parent.subject, &parent.project_name);
                let text = format!("Dưới #{id} {subject}, trong {project}");
                (text.into(), Tone::Plain)
            }
            Some(Err(why)) => (why.clone(), Tone::Bad),
        };
        let failed = tone == Tone::Bad;
        let again = failed.then(|| {
            Button::new("leave-parent-retry")
                .small()
                .label("Thử lại")
                .on_click(cx.listener(|this, _, _, cx| this.find_parent(cx)))
        });
        v_flex()
            .gap_1()
            .child(note("leave-parent", text, tone, cx))
            .children(again.map(|b| h_flex().child(b)))
            .into_any_element()
    }

    fn form(&self, settings: &Settings, kind: &LeaveType, cx: &mut Context<Self>) -> AnyElement {
        let kinds: Vec<_> = settings
            .leave_types
            .iter()
            .map(|k| short_label(&k.label))
            .collect();
        let at = settings.leave_types.iter().position(|k| k.key == kind.key);
        let keys: Vec<_> = settings.leave_types.iter().map(|k| k.key.clone()).collect();
        let form = cx.entity();
        let kinds = segmented(
            "leave-kind",
            kinds,
            at.unwrap_or(0),
            move |n, window, cx| {
                form.update(cx, |form, cx| {
                    form.kind = keys[n].clone();
                    form.follow(window, cx);
                });
            },
            cx,
        );
        let form = cx.entity();
        let spans = SPANS.map(|(_, label)| label);
        let spans = segmented(
            "leave-span",
            spans,
            self.span,
            move |n, window, cx| {
                form.update(cx, |form, cx| {
                    form.span = n;
                    form.follow(window, cx);
                });
            },
            cx,
        );
        let book = self.book.read(cx).year(self.date.year());
        let known = book.and_then(|y| y.entries.as_deref()).unwrap_or_default();
        let blocked = why_not(settings, self.date, self.span(), known);
        let named = self.subject.read(cx).value();
        let empty = named.trim().is_empty();
        let input = Input::new(&self.subject).small();
        let subject = text_box("leave-subject", &self.subject, named, input);
        let hours = hours_text(self.span().hours(settings.hours_per_day));
        let label = match self.preparing {
            true => "Đang chuẩn bị…".to_string(),
            false => format!("Ghi {hours} nghỉ lên Redmine…"),
        };
        let found = matches!(self.parent, Some(Ok(_)));
        let submit = Button::new("leave-submit")
            .primary()
            .small()
            .label(label)
            .disabled(self.preparing || !found || empty || blocked.is_some())
            .on_click(cx.listener(|this, _, _, cx| this.submit(cx)));
        let cancel = Button::new("leave-cancel")
            .ghost()
            .small()
            .label("Huỷ")
            .on_click(cx.listener(|_, _, _, cx| cx.emit(Event::Cancel)));
        let unnamed = settings.leave_name.trim().is_empty().then(|| {
            let text = "Đặt tên của bạn (ví dụ “BE - Tên”) trong Cài đặt để tên issue nghỉ giống của mọi người.";
            missing_settings("leave-name-hint", text, cx)
        });
        let parent = self.parent_line(cx);
        v_flex()
            .gap_2()
            .child(field("Loại nghỉ", kinds, cx))
            .child(field("Thời gian nghỉ", spans, cx))
            .children(self.balance(settings, kind, cx))
            .child(field("Tên issue nghỉ", subject, cx))
            .children(unnamed)
            .child(parent)
            .children(blocked.map(|why| note("leave-blocked", why, Tone::Bad, cx)))
            .children(
                self.error
                    .clone()
                    .map(|e| note("leave-form-error", e, Tone::Bad, cx)),
            )
            .child(h_flex().flex_wrap().gap_2().child(submit).child(cancel))
            .into_any_element()
    }
}

impl Render for LeaveForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let settings = model::service(cx).settings();
        match self.chosen(&settings) {
            Some(kind) => self.form(&settings, &kind, cx),
            None => {
                let text =
                    "Chưa có loại nghỉ nào. Vào Cài đặt, mục Nghỉ phép, bấm “Tìm trên Redmine”.";
                missing_settings("leave-none", text, cx)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn short_labels_keep_other_names() {
        assert_eq!(super::short_label("Nghỉ phép năm"), "Phép năm");
        assert_eq!(super::short_label("Việc riêng"), "Việc riêng");
    }
}
