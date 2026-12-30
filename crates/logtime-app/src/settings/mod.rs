//! Settings: a form in four groups with one save. Google, the notes for the AI and what the app
//! remembers are kept on their own, as they are changed.

mod about;
mod account;
mod agent;
mod app;
mod google;
mod profile;
mod recurring;
mod work;

use std::time::Duration;

use gpui_kit::base::{Disableable as _, TestSupportExt as _};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState, TextareaState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::*;
use logtime_core::Settings;
use logtime_service::settings::{Group, check, parse_holidays};
use logtime_service::{Failure, ToolStatus};
use redmine_client::{Activity, Tracker};

use crate::model::kept::Kept;
use crate::model::update::Updates;
use crate::motion::enter;
use crate::setup::normalize_url;
use crate::widgets::{Tone, note, page_title, tabs, text_box};
use crate::{SaveSettings, leaving, menus, model, runtime};
use google::GoogleCard;
use profile::ProfileCard;
use recurring::RecurringRow;
use work::LeaveRow;

pub enum Event {
    /// The form is on disk.
    Saved,
    /// It is not; the page says why.
    NotSaved,
}

impl EventEmitter<Event> for SettingsPage {}

const TABS: [(&str, &str); 4] = [
    ("settings-tab-account", "Tài khoản"),
    ("settings-tab-work", "Lịch & nghỉ phép"),
    ("settings-tab-ai", "Ghi giờ & AI"),
    ("settings-tab-app", "Ứng dụng"),
];

fn tab_of(group: Group) -> usize {
    match group {
        Group::Account => 0,
        Group::Work => 1,
        Group::Ai => 2,
        Group::App => 3,
    }
}

/// How long "Đã lưu cài đặt." stays.
const SAID_FOR: Duration = Duration::from_millis(2500);

type Said = (SharedString, Tone);

/// What Redmine offers to choose from.
#[derive(Default)]
struct Lists {
    activities: Vec<Activity>,
    trackers: Vec<Tracker>,
    loading: bool,
    error: Option<SharedString>,
}

/// The boxes of the form that are always there.
struct Boxes {
    url: Entity<InputState>,
    key: Entity<InputState>,
    hours: Entity<InputState>,
    holidays: Entity<TextareaState>,
    leave_name: Entity<InputState>,
    model: Entity<InputState>,
    time: Entity<InputState>,
}

pub struct SettingsPage {
    pub focus: FocusHandle,
    tab: usize,
    /// What is on disk.
    saved: Settings,
    /// What is chosen on the page; the text of the boxes is read from them.
    draft: Settings,
    boxes: Boxes,
    leave: Vec<LeaveRow>,
    recurring: Vec<RecurringRow>,
    lists: Lists,
    saving: bool,
    said: Option<Said>,
    said_until: Option<Task<()>>,
    /// About the connection to Redmine.
    connection: Option<Said>,
    checking: bool,
    forgetting_key: bool,
    finding_leave: bool,
    leave_said: Option<Said>,
    /// None until they were looked for.
    tools: Option<Vec<ToolStatus>>,
    testing_ai: bool,
    ai_said: Option<Said>,
    /// How many tasks are remembered.
    remembered: usize,
    forgetting_tasks: bool,
    app_said: Option<Said>,
    updates: Entity<Updates>,
    /// The install command was just copied.
    copied: bool,
    google: Entity<GoogleCard>,
    profile: Entity<ProfileCard>,
    /// The boxes; those of the rows go with their row.
    _subs: Vec<Subscription>,
}

/// A number as typed in Vietnamese or English; not a number when it is not one.
fn number(text: &str) -> f64 {
    text.trim().replace(',', ".").parse().unwrap_or(f64::NAN)
}

/// 8 → "8", 7.5 → "7.5".
fn number_text(n: f64) -> String {
    n.to_string()
}

fn is_same(a: &Settings, b: &Settings) -> bool {
    // `NaN`, from a box that holds no number, equals nothing: it counts as a change.
    a == b
}

impl SettingsPage {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let holidays = cx.new(|cx| {
            let input = TextareaState::new(window, cx).auto_grow(3, 8);
            input.placeholder("2026-09-02\n01/01/2027")
        });
        let mut boxed =
            |hint: &'static str| cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let boxes = Boxes {
            url: boxed("https://redmine.congty.vn"),
            key: boxed("Trong Redmine: Tài khoản của tôi → API access key"),
            hours: boxed("8"),
            holidays,
            leave_name: boxed("BE - Tên"),
            model: boxed("Để trống: mặc định của agent"),
            time: boxed("17:30"),
        };
        boxes
            .key
            .update(cx, |input, cx| input.set_masked(true, window, cx));
        let google = cx.new(|cx| GoogleCard::new(window, cx));
        let profile = cx.new(|cx| ProfileCard::new(window, cx));
        let mut subs = vec![
            cx.subscribe(&profile, |this, _, event: &profile::Suggested, cx| {
                this.draft.subtask_tracker_id = Some(event.0);
                this.changed(cx);
            }),
            // Saved from elsewhere: follow, unless something is being changed here.
            cx.observe_global_in::<model::SettingsSaved>(window, |this, window, cx| {
                if !this.dirty(cx) {
                    this.reset(window, cx);
                }
            }),
        ];
        let Boxes {
            url,
            key,
            hours,
            leave_name,
            model,
            time,
            ..
        } = &boxes;
        for input in [url, key, hours, leave_name, model, time] {
            subs.push(Self::watch(input, cx));
        }
        subs.push(
            cx.subscribe(&boxes.holidays, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.changed(cx);
                }
            }),
        );
        let updates = cx.global::<Kept>().updates.clone();
        subs.push(cx.observe(&updates, |_, _, cx| cx.notify()));
        let mut page = Self {
            focus: cx.focus_handle(),
            tab: 0,
            saved: Settings::default(),
            draft: Settings::default(),
            boxes,
            leave: Vec::new(),
            recurring: Vec::new(),
            lists: Lists::default(),
            saving: false,
            said: None,
            said_until: None,
            connection: None,
            checking: false,
            forgetting_key: false,
            finding_leave: false,
            leave_said: None,
            tools: None,
            testing_ai: false,
            ai_said: None,
            remembered: 0,
            forgetting_tasks: false,
            app_said: None,
            updates,
            copied: false,
            google,
            profile,
            _subs: subs,
        };
        page.reset(window, cx);
        page
    }

    /// Typing in `input` changes the form.
    fn watch(input: &Entity<InputState>, cx: &mut Context<Self>) -> Subscription {
        cx.subscribe(input, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.changed(cx);
            }
        })
    }

    /// Something on the form is different: what was said about the old values is out of date.
    fn changed(&mut self, cx: &mut Context<Self>) {
        if self
            .said
            .as_ref()
            .is_some_and(|(_, tone)| *tone == Tone::Bad)
        {
            self.said = None;
        }
        leaving::set_unsaved(self.dirty(cx), cx);
        let tracker = self.draft.subtask_tracker_id;
        self.profile.update(cx, |p, cx| p.follow(tracker, None, cx));
        cx.notify();
    }

    /// Puts what is on disk back in the form.
    pub fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let settings = model::service(cx).settings();
        let holidays: Vec<_> = settings.holidays.iter().map(|d| d.to_string()).collect();
        let boxes = &self.boxes;
        for (input, text) in [
            (&boxes.url, settings.redmine_url.clone()),
            (&boxes.key, String::new()),
            (&boxes.hours, number_text(settings.hours_per_day)),
            (&boxes.leave_name, settings.leave_name.clone()),
            (&boxes.model, settings.ai_model.clone()),
            (&boxes.time, settings.reminder_time.clone()),
        ] {
            input.update(cx, |input, cx| input.set_value(text, window, cx));
        }
        boxes.holidays.update(cx, |input, cx| {
            input.set_value(holidays.join("\n"), window, cx)
        });
        self.saved = settings.clone();
        self.draft = settings;
        self.fill_leave(window, cx);
        self.fill_recurring(window, cx);
        self.changed(cx);
    }

    /// The page comes on screen, on the group of `group` when one is asked for.
    pub fn open(&mut self, group: Option<Group>, cx: &mut Context<Self>) {
        if let Some(group) = group {
            self.tab = tab_of(group);
        }
        self.follow_login_choice(cx);
        self.remembered = model::service(cx).memory_count().unwrap_or_default();
        self.forgetting_tasks = false;
        self.forgetting_key = false;
        self.read_lists(cx);
        self.look_for_tools(cx);
        self.google.update(cx, |google, cx| google.read(cx));
        cx.notify();
    }

    /// The app itself turns this on when Claude refuses the key of the user's own settings.
    fn follow_login_choice(&mut self, cx: &App) {
        let now = model::service(cx).settings().claude_ignore_user_settings;
        if self.saved.claude_ignore_user_settings != now {
            self.saved.claude_ignore_user_settings = now;
            self.draft.claude_ignore_user_settings = now;
        }
    }

    fn read_lists(&mut self, cx: &mut Context<Self>) {
        let service = model::service(cx);
        if !service.is_configured() || self.lists.loading {
            return;
        }
        self.lists.loading = true;
        self.lists.error = None;
        cx.notify();
        cx.spawn(async move |page, cx| {
            let answer = runtime::run(async move {
                Ok((service.activities().await?, service.trackers().await?))
            })
            .await;
            let _ = page.update(cx, |page, cx| {
                page.lists.loading = false;
                match answer {
                    Ok((activities, trackers)) => {
                        page.lists.activities = activities;
                        page.lists.trackers = trackers.clone();
                        let tracker = page.draft.subtask_tracker_id;
                        page.profile
                            .update(cx, |p, cx| p.follow(tracker, Some(trackers), cx));
                    }
                    Err(failure) => page.lists.error = Some(failure.message.into()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn typed(input: &Entity<InputState>, cx: &App) -> String {
        input.read(cx).value().to_string()
    }

    /// The settings the form stands for. A holiday that cannot be read leaves the saved ones.
    fn collect(&self, cx: &App) -> Settings {
        let boxes = &self.boxes;
        let holidays = parse_holidays(&boxes.holidays.read(cx).value());
        Settings {
            redmine_url: normalize_url(&Self::typed(&boxes.url, cx)),
            hours_per_day: number(&Self::typed(&boxes.hours, cx)),
            holidays: holidays.unwrap_or_else(|_| self.saved.holidays.clone()),
            leave_name: Self::typed(&boxes.leave_name, cx),
            ai_model: Self::typed(&boxes.model, cx).trim().to_string(),
            reminder_time: Self::typed(&boxes.time, cx).trim().to_string(),
            leave_types: self.leave.iter().map(|row| row.collect(cx)).collect(),
            recurring: self.recurring.iter().map(|row| row.collect(cx)).collect(),
            ..self.draft.clone()
        }
    }

    pub fn dirty(&self, cx: &App) -> bool {
        parse_holidays(&self.boxes.holidays.read(cx).value()).is_err()
            || !Self::typed(&self.boxes.key, cx).trim().is_empty()
            || !is_same(&self.collect(cx), &self.saved)
    }

    fn refuse(&mut self, group: Option<Group>, message: String, cx: &mut Context<Self>) {
        if let Some(group) = group {
            self.tab = tab_of(group);
        }
        self.said = Some((message.into(), Tone::Bad));
        cx.emit(Event::NotSaved);
        cx.notify();
    }

    pub fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.saving {
            return;
        }
        let settings = self.collect(cx);
        let holidays = parse_holidays(&self.boxes.holidays.read(cx).value()).map(drop);
        let right = holidays
            .and_then(|()| self.check_leave(cx))
            .and_then(|()| check(&settings));
        if let Err(wrong) = right {
            return self.refuse(Some(wrong.group), wrong.message, cx);
        }
        self.saving = true;
        self.said = None;
        cx.notify();
        let key = Self::typed(&self.boxes.key, cx).trim().to_string();
        let service = model::service(cx);
        cx.spawn_in(window, async move |page, cx| {
            let answer = runtime::run(async move {
                service.save_settings(settings)?;
                if !key.is_empty() {
                    service.save_api_key(&key)?;
                }
                // Saved all the same when the system refuses.
                Ok(service.apply_start_at_login().err())
            })
            .await;
            let _ = page.update_in(cx, |page, window, cx| page.after_save(answer, window, cx));
        })
        .detach();
    }

    fn after_save(
        &mut self,
        answer: Result<Option<Failure>, Failure>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.saving = false;
        let warning = match answer {
            Ok(warning) => warning,
            Err(failure) => return self.refuse(None, failure.message, cx),
        };
        self.reset(window, cx);
        self.said = Some(match warning {
            Some(failure) => (failure.message.into(), Tone::Bad),
            None => ("Đã lưu cài đặt.".into(), Tone::Good),
        });
        self.read_lists(cx);
        model::settings_saved(cx);
        cx.emit(Event::Saved);
        // Taking the place of the last one, which would cut this message short.
        self.said_until = Some(cx.spawn(async move |page, cx| {
            cx.background_executor().timer(SAID_FOR).await;
            let _ = page.update(cx, |page, cx| {
                if page
                    .said
                    .as_ref()
                    .is_some_and(|(_, tone)| *tone == Tone::Good)
                {
                    page.said = None;
                    cx.notify();
                }
            });
        }));
    }

    /// A text box of the form, readable by tests.
    fn text_box(id: impl Into<ElementId>, input: &Entity<InputState>, cx: &App) -> AnyElement {
        let text = Self::typed(input, cx);
        text_box(id, input, text, Input::new(input).small()).into_any_element()
    }

    fn lists_note(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.lists.loading {
            let text = "Đang đọc hoạt động và tracker từ Redmine…";
            return Some(note("settings-lists-loading", text, Tone::Muted, cx));
        }
        let error = self.lists.error.clone()?;
        let again = Button::new("settings-lists-retry")
            .small()
            .label("Thử lại")
            .on_click(cx.listener(|this, _, _, cx| this.read_lists(cx)));
        let line = h_flex()
            .flex_wrap()
            .gap_2()
            .child(note("settings-lists-error", error, Tone::Bad, cx))
            .child(again);
        Some(line.into_any_element())
    }

    /// Only while there is something to save, or the outcome of a save.
    fn save_bar(&self, dirty: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !dirty && self.said.is_none() {
            return None;
        }
        let said = match &self.said {
            Some((text, Tone::Bad)) => note("settings-error", text.clone(), Tone::Bad, cx),
            Some((text, tone)) if !dirty => note("settings-saved", text.clone(), *tone, cx),
            _ => note("settings-dirty", "Có thay đổi chưa lưu.", Tone::Muted, cx),
        };
        let save = dirty.then(|| {
            Button::new("settings-save")
                .primary()
                .small()
                .label(if self.saving {
                    "Đang lưu…"
                } else {
                    "Lưu cài đặt"
                })
                .tooltip(menus::tip("Lưu cài đặt", &SaveSettings))
                .disabled(self.saving)
                .on_click(cx.listener(|this, _, window, cx| this.save(window, cx)))
        });
        let bar = h_flex()
            .flex_shrink_0()
            .gap_2()
            .pt_2()
            .border_t_1()
            .border_color(cx.theme().border)
            .child(div().flex_1().min_w_0().child(said))
            .children(save);
        Some(enter("save-bar", bar))
    }
}

/// A card as high as its row.
fn card(cx: &App) -> Div {
    crate::widgets::card(cx).flex_grow(1.)
}

/// A sentence under a card's heading.
fn hint(text: impl Into<SharedString>, cx: &App) -> AnyElement {
    div()
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .child(text.into())
        .into_any_element()
}

fn said(id: &'static str, said: &Option<Said>, cx: &App) -> Option<AnyElement> {
    let (text, tone) = said.as_ref()?;
    Some(note(id, text.clone(), *tone, cx))
}

/// A field that shares its row, for lists whose values are long.
fn grows(field: Div) -> Div {
    field.flex_1().min_w(px(180.))
}

impl Render for SettingsPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dirty = self.dirty(cx);
        let page = cx.entity();
        let tabs = tabs(&TABS, self.tab, move |n, _, cx| {
            page.update(cx, |page, cx| {
                page.tab = n;
                cx.notify();
            });
        });
        let cards = match self.tab {
            0 => self.account(cx),
            1 => self.work(cx),
            2 => self.ai(cx),
            _ => self.app(cx),
        };
        // Two columns where they fit; the cards of a row are as high as the higher one.
        let columns = if window.viewport_size().width < px(1000.) {
            1
        } else {
            2
        };
        let mut cards = cards.into_iter().enumerate().peekable();
        // Short cards share what is left of the page.
        let mut rows = v_flex().flex_grow(1.).flex_shrink_0().gap_3();
        while cards.peek().is_some() {
            let row = cards.by_ref().take(columns).map(|(n, card)| {
                v_flex()
                    .id(("settings-card", n))
                    .test_support()
                    .flex_1()
                    .min_w_0()
                    .child(card)
            });
            rows = rows.child(
                h_flex()
                    .flex_grow(1.)
                    .flex_shrink_0()
                    .items_stretch()
                    .gap_3()
                    .children(row),
            );
        }
        let lists = self.lists_note(cx);
        let bar = self.save_bar(dirty, cx);
        v_flex()
            .id("page-settings")
            .test_support()
            .key_context("Settings")
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &SaveSettings, window, cx| {
                if this.dirty(cx) {
                    this.save(window, cx);
                }
            }))
            .size_full()
            .p_3()
            .gap_3()
            .child(page_title("Cài đặt"))
            .child(tabs)
            .children(lists)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(v_flex().size_full().overflow_y_scrollbar().child(rows)),
            )
            .children(bar)
    }
}
