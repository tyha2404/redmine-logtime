//! The window: title bar, activity bar, the current page and the status bar.

mod chrome;
mod keys;
mod unsaved;
mod updates;

use std::time::Duration;

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::menu::AppMenuBar;
use gpui_kit::component::{ActiveTheme as _, TitleBar, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use logtime_config::{UiState, WindowState};
use logtime_service::settings::Group;

use crate::calendar::{CalendarPage, Fill};
use crate::history::HistoryPage;
use crate::leave::LeavePage;
use crate::model::SettingsSaved;
use crate::model::batches::Batches;
use crate::model::calendar::{Calendar, today};
use crate::model::kept::Kept;
use crate::model::quit::Request;
use crate::model::session::{Session, data_warning};
use crate::model::update::Updates;
use crate::motion::enter;
use crate::report::ReportPage;
use crate::settings::SettingsPage;
use crate::setup::{Event as SetupEvent, SetupPage};
use crate::{
    CloseWindow, GoCalendar, GoHistory, GoLeave, GoReport, OpenLeaveSettings, OpenPalette,
    OpenSettings, leaving, model, shell,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Calendar,
    Report,
    Leave,
    History,
    Settings,
}

impl Page {
    /// The command that opens it.
    fn action(self) -> Box<dyn Action> {
        match self {
            Page::Calendar => Box::new(GoCalendar),
            Page::Report => Box::new(GoReport),
            Page::Leave => Box::new(GoLeave),
            Page::History => Box::new(GoHistory),
            Page::Settings => Box::new(OpenSettings),
        }
    }
}

pub struct Workspace {
    focus: FocusHandle,
    /// First run: the setup screen is all there is.
    setup: Option<Entity<SetupPage>>,
    page: Page,
    /// The tray asked for today's report, waiting for the day's hours; true to match it from
    /// Google Chat.
    asked_day: Option<bool>,
    calendar: Entity<Calendar>,
    calendar_page: Entity<CalendarPage>,
    report_page: Entity<ReportPage>,
    leave_page: Entity<LeavePage>,
    batches: Entity<Batches>,
    history_page: Entity<HistoryPage>,
    settings_page: Entity<SettingsPage>,
    /// Where to go once the settings are saved.
    after_save: Option<Page>,
    window: AnyWindowHandle,
    palette: Option<keys::OpenedPalette>,
    /// In the title bar, where the system has no menu bar of its own.
    menu_bar: Option<Entity<AppMenuBar>>,
    session: Entity<Session>,
    updates: Entity<Updates>,
    /// Writes the window size once resizing pauses.
    window_save: Option<Task<()>>,
    _subs: Vec<Subscription>,
}

impl Workspace {
    /// Opens today's report; with `quick`, filled from Google Chat and matched.
    pub fn log_today(&mut self, quick: bool, cx: &mut Context<Self>) {
        // Behind a dialog, or before the setup is done, the window only shows.
        self.when_free(cx, move |this, _, cx| {
            if this.setup.is_none() {
                this.asked_day = Some(quick);
                this.calendar.update(cx, |c, cx| c.select(today(), cx));
                this.go(Page::Calendar, cx);
            }
        });
    }

    /// Goes on with what the tray asked once today's hours are the ones on Redmine now.
    fn open_asked_day(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.page != Page::Calendar || !self.calendar.read(cx).settled() {
            return;
        }
        if let Some(quick) = self.asked_day.take() {
            self.calendar_page
                .update(cx, |page, cx| page.report_day(quick, window, cx));
        }
    }

    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        window.on_window_should_close(cx, |window, cx| {
            leaving::may(Request::CloseWindow, window, cx)
        });
        shell::set_main(cx.entity().downgrade(), cx);
        let kept = cx.global::<Kept>().clone();
        let (calendar, leave, report) = (kept.calendar, kept.leave, kept.report);
        let (batches, session, updates) = (kept.batches, kept.session, kept.updates);
        let leave_page = cx.new(|cx| LeavePage::new(leave.clone(), cx));
        let calendar_page = cx.new(|cx| CalendarPage::new(calendar.clone(), leave, window, cx));
        let report_page = cx.new(|cx| ReportPage::new(report.clone(), window, cx));
        let history_page = cx.new(|cx| HistoryPage::new(batches.clone(), cx));
        let settings_page = cx.new(|cx| SettingsPage::new(window, cx));
        listen_to_navigation(cx);
        let mut url = model::service(cx).settings().redmine_url;
        let subs = vec![
            cx.observe(&session, |_, _, cx| cx.notify()),
            cx.observe_in(&updates, window, |this, _, window, cx| {
                this.announce_update(window, cx);
                cx.notify();
            }),
            cx.observe_in(&calendar, window, |this, _, window, cx| {
                this.open_asked_day(window, cx);
            }),
            cx.subscribe_in(
                &calendar_page,
                window,
                |this, _, fill: &Fill, window, cx| {
                    this.go(Page::Report, cx);
                    let dates = fill.0.clone();
                    this.report_page
                        .update(cx, |page, cx| page.fill(dates, window, cx));
                },
            ),
            cx.subscribe(&settings_page, Self::settings_answered),
            cx.observe_global::<SettingsSaved>(move |_, cx| {
                let now = model::service(cx).settings().redmine_url;
                let moved = std::mem::replace(&mut url, now.clone()) != now;
                report.update(cx, |report, cx| match moved {
                    true => report.forget(cx),
                    false => report.refresh(cx),
                });
                cx.notify();
            }),
            cx.on_focus_lost(window, Self::focus_lost),
            cx.observe_window_bounds(window, |this, window, cx| this.remember_window(window, cx)),
        ];
        let mut this = Self {
            focus,
            setup: None,
            page: kept.page,
            asked_day: None,
            calendar,
            calendar_page,
            report_page,
            leave_page,
            batches,
            history_page,
            settings_page,
            after_save: None,
            window: window.window_handle(),
            palette: None,
            menu_bar: cfg!(target_os = "linux").then(|| AppMenuBar::new(cx)),
            session,
            updates,
            window_save: None,
            _subs: subs,
        };
        if model::service(cx).is_configured() {
            this.enter(kept.page, cx);
        } else {
            this.start_setup(window, cx);
        }
        // Found while the window was closed.
        cx.defer_in(window, |this, window, cx| this.announce_update(window, cx));
        this
    }

    fn remember_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let bounds = window.bounds();
        let state = WindowState {
            width: bounds.size.width.to_f64() as f32,
            height: bounds.size.height.to_f64() as f32,
            maximized: window.is_maximized(),
        };
        let paths = model::service(cx).paths().clone();
        self.window_save = Some(cx.spawn(async move |_, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(500))
                .await;
            if let Err(e) = UiState::update(&paths, |ui| ui.window = Some(state)) {
                tracing::warn!("cannot remember the window size: {e}");
            }
        }));
    }

    fn start_setup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let setup = cx.new(|cx| SetupPage::new(window, cx));
        self._subs.push(cx.subscribe_in(
            &setup,
            window,
            |this, _, event: &SetupEvent, window, cx| {
                this.focus.focus(window, cx);
                let page = match event {
                    SetupEvent::Connected => Page::Calendar,
                    SetupEvent::OpenSettings => Page::Settings,
                };
                this.enter(page, cx);
            },
        ));
        self.setup = Some(setup);
    }

    fn enter(&mut self, page: Page, cx: &mut Context<Self>) {
        self.setup = None;
        model::settings_saved(cx);
        if model::service(cx).is_configured() {
            self.session.update(cx, |s, cx| s.load(cx));
        }
        self.go(page, cx);
    }

    fn go(&mut self, page: Page, cx: &mut Context<Self>) {
        self.open(page, None, cx);
    }

    /// Goes to `page`, to a group of it for Settings. Unsaved settings are asked about first.
    fn open(&mut self, page: Page, group: Option<Group>, cx: &mut Context<Self>) {
        let leaves = self.page == Page::Settings && page != Page::Settings;
        if leaves && self.setup.is_none() && self.settings_page.read(cx).dirty(cx) {
            return self.ask_about_settings(page, cx);
        }
        self.page = page;
        cx.global_mut::<Kept>().page = page;
        self.palette = None;
        self.when_free(cx, |this, window, cx| this.focus_page(window, cx));
        match page {
            Page::Calendar => self.calendar.update(cx, |c, cx| c.reload(cx)),
            Page::Leave => self.leave_page.update(cx, |p, cx| p.reload(cx)),
            Page::History => self.batches.update(cx, |b, cx| b.reload(cx)),
            Page::Settings => self.settings_page.update(cx, |p, cx| p.open(group, cx)),
            Page::Report => {
                let report = cx.global::<Kept>().report.clone();
                report.update(cx, |r, cx| r.recheck(cx));
            }
        }
        cx.notify();
    }

    fn page_body(&self) -> AnyElement {
        match self.page {
            Page::Calendar => self.calendar_page.clone().into_any_element(),
            Page::Report => self.report_page.clone().into_any_element(),
            Page::Leave => self.leave_page.clone().into_any_element(),
            Page::History => self.history_page.clone().into_any_element(),
            Page::Settings => self.settings_page.clone().into_any_element(),
        }
    }
}

/// Pages can be opened from anywhere but behind a dialog.
fn listen_to_navigation(cx: &mut Context<Workspace>) {
    fn on<A: Action>(page: Page, group: Option<Group>, cx: &mut Context<Workspace>) {
        let workspace = cx.entity().downgrade();
        App::on_action(cx, move |_: &A, cx| {
            let _ = workspace.update(cx, |workspace, cx| {
                if workspace.setup.is_none() {
                    workspace.when_free(cx, move |this, _, cx| {
                        this.asked_day = None;
                        this.open(page, group, cx);
                    });
                }
            });
        });
    }
    on::<GoCalendar>(Page::Calendar, None, cx);
    on::<GoReport>(Page::Report, None, cx);
    on::<GoLeave>(Page::Leave, None, cx);
    on::<GoHistory>(Page::History, None, cx);
    on::<OpenSettings>(Page::Settings, None, cx);
    on::<OpenLeaveSettings>(Page::Settings, Some(Group::Work), cx);
}

impl Render for Workspace {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (ground, ink, warning) = (theme.background, theme.foreground, theme.warning);
        let notice = data_warning(&model::service(cx));
        let body = match &self.setup {
            Some(setup) => setup.clone().into_any_element(),
            None => v_flex()
                .size_full()
                .child(
                    h_flex()
                        .flex_1()
                        .min_h_0()
                        .items_stretch()
                        .child(self.activity_bar(cx))
                        .child(enter(
                            ("page", self.page as usize),
                            div().flex_1().min_w_0().child(self.page_body()),
                        )),
                )
                .child(self.status_bar(cx))
                .into_any_element(),
        };
        let warning = notice.map(|text| {
            div()
                .id("data-warning")
                .test_support()
                .aria_label(text.clone())
                .flex_shrink_0()
                .px_3()
                .py_1()
                .text_sm()
                .text_color(warning)
                .child(text)
        });
        v_flex()
            .key_context("Workspace")
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &OpenPalette, window, cx| {
                this.open_palette(window, cx);
            }))
            .on_action(|_: &CloseWindow, window, cx| {
                if leaving::may(Request::CloseWindow, window, cx) {
                    window.remove_window();
                }
            })
            .relative()
            .size_full()
            .bg(ground)
            .text_color(ink)
            .child(
                // No text: the window title is the system's to show. Without a native menu bar
                // the menus sit here.
                TitleBar::new().children(self.menu_bar.clone().map(|bar| div().px_2().child(bar))),
            )
            .when_some(warning, |window, banner| window.child(banner))
            .child(div().flex_1().min_h_0().child(body))
            .children(self.palette.as_ref().map(|p| p.view.clone()))
    }
}
