//! What the agent learnt about this Redmine, mainly how to spot parent tasks, and the user's own
//! notes for it. Kept on its own, not with "Lưu cài đặt".

use gpui_kit::base::Disableable as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::*;
use logtime_service::{Profile, Progress};
use redmine_client::Tracker;

use super::card;
use super::{Said, hint, said};
use crate::ai_log::ai_log;
use crate::model::report::Run;
use crate::widgets::{Tone, field, note, section, text_box};
use crate::{fmt, model, runtime};

/// The tracker for new sub-tasks the agent suggests, taken over by the user.
pub struct Suggested(pub u32);

impl EventEmitter<Suggested> for ProfileCard {}

pub struct ProfileCard {
    profile: Option<Profile>,
    notes: Entity<TextareaState>,
    trackers: Vec<Tracker>,
    /// The tracker chosen on the form.
    chosen: Option<u32>,
    run: Option<Run>,
    log: Vec<SharedString>,
    error: Option<Said>,
    notes_said: Option<Said>,
    _sub: Subscription,
}

impl ProfileCard {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (profile, error) = match model::service(cx).profile() {
            Ok(profile) => (profile, None),
            Err(failure) => (None, Some((failure.message.into(), Tone::Bad))),
        };
        let text = profile.as_ref().map(|p| p.user_notes.clone());
        let notes = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(4, 10)
                .placeholder("Ví dụ: Task cha luôn là tracker Feature do BA tạo.")
                .default_value(text.unwrap_or_default())
        });
        let _sub = cx.subscribe(&notes, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.notes_said = None;
                cx.notify();
            }
        });
        Self {
            profile,
            notes,
            trackers: Vec::new(),
            chosen: None,
            run: None,
            log: Vec::new(),
            error,
            notes_said: None,
            _sub,
        }
    }

    /// Follows the form: the chosen tracker, and the names of all of them once read.
    pub fn follow(
        &mut self,
        chosen: Option<u32>,
        trackers: Option<Vec<Tracker>>,
        cx: &mut Context<Self>,
    ) {
        self.chosen = chosen;
        if let Some(trackers) = trackers {
            self.trackers = trackers;
        }
        cx.notify();
    }

    fn discover(&mut self, cx: &mut Context<Self>) {
        if self.run.is_some() {
            return;
        }
        self.run = Some(Run::start("Đang đọc cấu trúc Redmine", cx));
        self.error = None;
        self.log.clear();
        cx.notify();
        let service = model::service(cx);
        let (progress, mut lines) = tokio::sync::mpsc::unbounded_channel::<String>();
        cx.spawn(async move |card, cx| {
            while let Some(line) = lines.recv().await {
                let _ = card.update(cx, |card, cx| {
                    card.log.push(line.into());
                    cx.notify();
                });
            }
        })
        .detach();
        cx.spawn(async move |card, cx| {
            let answer = runtime::run(async move {
                let mut on_progress = |p: Progress| {
                    let _ = progress.send(p.text);
                };
                service.discover_profile(&mut on_progress).await
            })
            .await;
            let _ = card.update(cx, |card, cx| {
                card.run = None;
                match answer {
                    Ok(profile) => card.profile = Some(profile),
                    Err(failure) => card.error = Some((failure.message.into(), Tone::Bad)),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn save_notes(&mut self, cx: &mut Context<Self>) {
        let notes = self.notes.read(cx).value().to_string();
        self.notes_said = Some(match model::service(cx).save_notes(&notes) {
            Ok(profile) => {
                self.profile = Some(profile);
                ("Đã lưu ghi chú.".into(), Tone::Good)
            }
            Err(failure) => (failure.message.into(), Tone::Bad),
        });
        cx.notify();
    }

    fn tracker_name(&self, id: u32) -> String {
        let known = self.trackers.iter().find(|t| t.id == id);
        known.map_or_else(|| format!("#{id}"), |t| t.name.clone())
    }

    fn found(&self, profile: &Profile, cx: &App) -> AnyElement {
        let rule = &profile.parent_rule;
        let description = match rule.description.trim() {
            "" => "Chưa xác định được quy tắc task cha.",
            text => text,
        };
        let people: Vec<_> = rule
            .role_names
            .iter()
            .chain(&rule.author_names)
            .cloned()
            .collect();
        let projects: Vec<_> = profile.projects.iter().map(|p| p.name.clone()).collect();
        let tracker = profile.subtask_tracker_id.map(|id| self.tracker_name(id));
        let facts = [
            ("Tracker task cha", rule.tracker_names.join(", ")),
            ("Người tạo", people.join(", ")),
            ("Tracker task con", tracker.unwrap_or_default()),
            ("Dự án", projects.join(", ")),
        ];
        let muted = cx.theme().muted_foreground;
        let facts = facts.into_iter().filter(|(_, value)| !value.is_empty());
        let facts = facts.map(|(name, value)| {
            h_flex()
                .items_start()
                .gap_2()
                .text_sm()
                .child(
                    div()
                        .w(px(130.))
                        .flex_shrink_0()
                        .text_color(muted)
                        .child(name),
                )
                .child(div().flex_1().min_w_0().child(value))
        });
        let more = [profile.summary.trim(), profile.naming.trim()].join(" ");
        v_flex()
            .gap_1()
            .child(note(
                "profile-rule",
                description.to_string(),
                Tone::Plain,
                cx,
            ))
            .children(facts)
            .child(hint(more.trim().to_string(), cx))
            .into_any_element()
    }

    fn structure(&self, cx: &mut Context<Self>) -> AnyElement {
        let known = self.profile.as_ref().filter(|p| p.generated_at.is_some());
        let running = self.run.as_ref().map(|run| {
            let stop =
                |_: &ClickEvent, _: &mut Window, cx: &mut App| model::service(cx).cancel_ai();
            ai_log("profile", run, &self.log, stop, cx)
        });
        let none = (known.is_none() && self.run.is_none()).then(|| {
            let text =
                "Chưa phân tích. Lưu cài đặt kết nối rồi bấm phân tích (mất khoảng 1–3 phút).";
            note("profile-none", text, Tone::Muted, cx)
        });
        let label = match (self.run.is_some(), known.is_some()) {
            (true, _) => "Đang phân tích…",
            (false, true) => "Phân tích lại",
            (false, false) => "Phân tích cấu trúc Redmine",
        };
        let run = Button::new("profile-run")
            .small()
            .label(label)
            .disabled(self.run.is_some() || !model::service(cx).is_configured())
            .on_click(cx.listener(|this, _, _, cx| this.discover(cx)));
        let suggested = known.and_then(|p| p.subtask_tracker_id);
        let suggested = suggested.filter(|id| Some(*id) != self.chosen).map(|id| {
            Button::new("profile-apply")
                .small()
                .label(format!("Dùng gợi ý: tracker {}", self.tracker_name(id)))
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(Suggested(id))))
        });
        let when = known.and_then(|p| p.generated_at.as_deref());
        let when = when.map(|at| hint(format!("Phân tích lúc {}", fmt::timestamp(at)), cx));
        let intro = "AI đọc Redmine (chỉ đọc) để biết task cha do BA tạo trông thế nào và tracker của task con.";
        card(cx)
            .child(section("Cấu trúc Redmine"))
            .child(hint(intro, cx))
            .children(known.map(|p| self.found(p, cx)))
            .children(none)
            .children(running)
            .children(said("profile-error", &self.error, cx))
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .child(run)
                    .children(suggested)
                    .children(when),
            )
            .into_any_element()
    }

    fn notes_card(&self, cx: &mut Context<Self>) -> AnyElement {
        let typed = self.notes.read(cx).value();
        let kept = self.profile.as_ref().map_or("", |p| p.user_notes.as_str());
        let save = Button::new("profile-save-notes")
            .small()
            .label("Lưu ghi chú")
            .disabled(typed.as_ref() == kept)
            .on_click(cx.listener(|this, _, _, cx| this.save_notes(cx)));
        let input = Textarea::new(&self.notes);
        let input = text_box("profile-notes", &self.notes, typed, input);
        let intro = "AI ưu tiên ghi chú này hơn kết quả tự phân tích khi tìm task cha cho báo cáo.";
        card(cx)
            .child(section("Ghi chú cho AI"))
            .child(hint(intro, cx))
            .child(field("Ghi chú", input, cx))
            .children(said("profile-said", &self.notes_said, cx))
            .child(h_flex().child(save))
            .into_any_element()
    }
}

impl Render for ProfileCard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .flex_grow(1.)
            .flex_shrink_0()
            .gap_3()
            .child(self.structure(cx))
            .child(self.notes_card(cx))
    }
}
