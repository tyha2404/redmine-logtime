//! UI tests drive the real window: a temporary data folder, a fake Redmine and secrets in memory.

mod google;
mod issues;
mod ledger;
mod redmine;
mod tray;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use chrono::Datelike as _;
use gpui_kit::component::Root;
use gpui_kit::test::{ElementSnapshot, TestWindowExt as _};
use gpui_kit::{
    AppContext as _, Bounds, ElementId, TestAppContext, WindowBounds, WindowHandle, WindowOptions,
    px, size,
};
use logtime_config::{Credentials, MemoryVault, Paths, Vault as _};
use logtime_service::Service;
use logtime_service::update::Source;
use serde_json::json;

use crate::workspace::Workspace;
pub use google::Google;
pub use issues::Issues;
pub use ledger::Ledger;
pub use redmine::Redmine;
pub use tray::FakeTray;

pub const KEY: &str = "0123456789abcdef0123456789abcdef01234567";

/// A day of the current month; tests use days that have passed when they can.
pub fn day_of_month(day: u32) -> chrono::NaiveDate {
    chrono::Local::now()
        .date_naive()
        .with_day(day)
        .expect("a day of this month")
}

/// Whether `id`, as Redmine sends it, is the one asked for in an address.
fn is_id(id: &serde_json::Value, asked: &str) -> bool {
    asked.parse().is_ok_and(|asked: u64| *id == asked)
}

/// The calendar cell of a day of the current month.
pub fn day_id(day: u32) -> (&'static str, usize) {
    day_id_of(day_of_month(day))
}

pub fn day_id_of(date: chrono::NaiveDate) -> (&'static str, usize) {
    (
        "day",
        date.format("%Y%m%d").to_string().parse().expect("digits"),
    )
}

/// Writes a program from another process: were it written here, a process started meanwhile by
/// another test would hold it open, and running it would fail with "text file busy".
fn program(file: &std::path::Path, script: &str) {
    let source = file.with_extension("source");
    std::fs::write(&source, script).expect("script");
    let copied = std::process::Command::new("/bin/sh")
        .args(["-c", "cp \"$1\" \"$2\" && chmod 755 \"$2\"", "sh"])
        .args([source.as_path(), file])
        .status();
    assert!(copied.expect("sh").success());
}

/// The app's data in a temporary folder, ready for one or more windows.
pub struct Machine {
    dir: Arc<tempfile::TempDir>,
    vault: MemoryVault,
    google: Option<logtime_service::GoogleEndpoints>,
    screen: Arc<Screen>,
    tray: Option<FakeTray>,
    updates: Option<Source>,
}

/// What the app opened on the screen: nothing is really opened.
#[derive(Default)]
struct Screen {
    opened: Mutex<Vec<String>>,
    /// The user signs in and agrees as soon as a page is opened.
    agrees: AtomicBool,
}

impl Machine {
    pub fn new() -> Self {
        Self {
            dir: Arc::new(tempfile::tempdir().expect("temp dir")),
            vault: MemoryVault::default(),
            google: None,
            screen: Arc::default(),
            tray: None,
            updates: None,
        }
    }

    /// The pages and folders opened so far.
    pub fn opened(&self) -> Vec<String> {
        self.screen.opened.lock().unwrap().clone()
    }

    pub fn browser_agrees(&self, agrees: bool) {
        self.screen.agrees.store(agrees, Ordering::Release);
    }

    pub fn paths(&self) -> Paths {
        Paths::under(self.dir.path())
    }

    /// A machine with `tray`; the reminder runs too.
    pub fn with_tray(mut self, tray: &FakeTray) -> Self {
        self.tray = Some(tray.clone());
        self
    }

    /// New versions come from `source`. Without one the app never asks.
    pub fn with_updates(mut self, source: Source) -> Self {
        self.updates = Some(source);
        self
    }

    /// As the 0.11 app left it: an address in the settings and the key in the keychain.
    pub fn configured_for(self, url: &str) -> Self {
        let paths = self.paths();
        std::fs::create_dir_all(&paths.config).expect("config dir");
        std::fs::write(
            paths.settings_file(),
            json!({ "redmine_url": url }).to_string(),
        )
        .expect("settings");
        self.vault
            .write(&json!({ "api_key": KEY }).to_string())
            .expect("key");
        self
    }

    /// Adds fields to the saved settings.
    pub fn settings(self, extra: serde_json::Value) -> Self {
        let path = self.paths().settings_file();
        let saved = std::fs::read(&path).expect("configured first");
        let mut settings: serde_json::Value = serde_json::from_slice(&saved).expect("json");
        for (key, value) in extra.as_object().expect("an object") {
            settings[key] = value.clone();
        }
        std::fs::write(path, settings.to_string()).expect("settings");
        self
    }

    /// A `claude` on the app's PATH that answers `analysis` after `seconds`.
    pub fn with_agent(self, analysis: &serde_json::Value, seconds: u32) -> Self {
        let bin = self.dir.path().join("bin");
        std::fs::create_dir_all(&bin).expect("bin dir");
        let answer = json!({"type": "result", "is_error": false, "result": "", "structured_output": analysis});
        let script =
            format!("#!/bin/sh\ncat > /dev/null\nsleep {seconds}\ncat <<'END'\n{answer}\nEND\n");
        program(&bin.join("claude"), &script);
        self
    }

    /// Google is `google`; `signed_in` as if connected before.
    pub fn with_google(mut self, google: &Google, signed_in: bool) -> Self {
        self.google = Some(google.endpoints());
        if signed_in {
            Credentials::with_vault(self.vault.clone())
                .set_google(Some(Google::auth()))
                .expect("vault");
        }
        self
    }

    /// The tasks written before, all under parent #42, and the chat group last used.
    pub fn remembers(self, tasks: &[&str]) -> Self {
        let service = self.service();
        let learned = tasks.iter().map(|text| logtime_service::Learned {
            text: text.to_string(),
            parent_id: 42,
            parent_subject: "Quản lý công nợ".into(),
            subtask_id: None,
            subtask_subject: text.to_string(),
            project_hint: String::new(),
            comment: String::new(),
        });
        service.remember_tasks(learned.collect()).expect("memory");
        self
    }

    pub fn remembers_group(self, space: &str) -> Self {
        let mut ui = logtime_config::UiState::load(&self.paths());
        ui.gchat_space = Some(space.into());
        ui.save(&self.paths()).expect("ui state");
        self
    }

    /// The app's service on this data, before any window.
    pub fn service(&self) -> Service {
        let credentials = Credentials::with_vault(self.vault.clone());
        let mut service = Service::with_credentials(self.paths(), credentials).expect("service");
        // Never the agents installed on this machine, which would use the developer's quota.
        let bin = self.dir.path().join("bin");
        service = service.with_agent_path(format!("{}:/bin:/usr/bin", bin.display()));
        let screen = self.screen.clone();
        service = service.with_opener(move |target| {
            screen.opened.lock().unwrap().push(target.to_string());
            if screen.agrees.load(Ordering::Acquire) {
                google::agree(target);
            }
            Ok(())
        });
        service = service.with_updates(self.updates.clone().unwrap_or(Source {
            manifest: "http://127.0.0.1:9/".into(),
            releases: "http://127.0.0.1:9/".into(),
            public_key: String::new(),
            current: crate::APP_VERSION.into(),
            platform: String::new(),
            target: None,
        }));
        if let Some(google) = &self.google {
            service = service.with_google(google.clone());
        }
        service
    }

    pub fn saved_key(&self) -> Option<String> {
        Credentials::with_vault(self.vault.clone())
            .api_key()
            .expect("vault")
    }

    pub fn open(&self, cx: &mut TestAppContext) -> Bench {
        self.open_sized(cx, 1280., 800.)
    }

    pub fn open_sized(&self, cx: &mut TestAppContext, width: f32, height: f32) -> Bench {
        cx.executor().allow_parking();
        cx.update(crate::init_ui);
        // Things are where they belong at once; the tests of motion turn it on.
        cx.update(|cx| cx.set_reduce_motion(true));
        let service = Arc::new(self.service());
        let window = cx.update(|cx| {
            crate::model::install(service, cx);
            crate::shell::install(cx);
            if let Some(tray) = &self.tray {
                crate::tray::install(|picks| tray.put_up(picks), cx);
                crate::model::reminder::start(cx);
            }
            if self.updates.is_some() {
                crate::model::update::start(cx);
            }
            let bounds = Bounds {
                origin: Default::default(),
                size: size(px(width), px(height)),
            };
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            };
            let (window, _) = gpui_kit::open_window(options, cx, |window, cx| {
                cx.new(|cx| Workspace::new(window, cx))
            })
            .expect("window");
            window.downcast::<Root>().expect("root")
        });
        let bench = Bench {
            window,
            _dir: self.dir.clone(),
        };
        bench.frame(cx);
        bench
    }
}

pub struct Bench {
    window: WindowHandle<Root>,
    /// The app reads and writes there for as long as the window is used.
    _dir: Arc<tempfile::TempDir>,
}

impl Bench {
    /// The window the app opened after this one was closed.
    pub fn reopened(self, cx: &mut TestAppContext) -> Self {
        let window = cx
            .update(|cx| cx.windows().first().copied())
            .expect("a window");
        let bench = Self {
            window: window.downcast::<Root>().expect("root"),
            _dir: self._dir,
        };
        bench.frame(cx);
        bench
    }

    /// Closes the window for real, after the app agreed.
    pub fn shut(&self, cx: &mut TestAppContext) {
        assert!(self.close(cx), "the window may close");
        let _ = cx.update_window(self.window.into(), |_, window, _| window.remove_window());
        cx.run_until_parked();
    }

    /// Draws again without letting time pass.
    pub fn still(&self, cx: &mut TestAppContext) {
        cx.run_until_parked();
        cx.update_window(self.window.into(), |_, window, cx| window.render_frame(cx))
            .unwrap();
        cx.run_until_parked();
    }

    pub fn frame(&self, cx: &mut TestAppContext) {
        cx.executor().advance_clock(Duration::from_millis(300));
        cx.run_until_parked();
        cx.update_window(self.window.into(), |_, window, cx| window.render_frame(cx))
            .unwrap();
        cx.run_until_parked();
    }

    pub fn find(
        &self,
        cx: &mut TestAppContext,
        id: impl Into<ElementId>,
    ) -> Option<ElementSnapshot> {
        let id = id.into();
        cx.update_window(self.window.into(), |_, window, _| window.try_find(id))
            .unwrap()
    }

    pub fn has(&self, cx: &mut TestAppContext, id: impl Into<ElementId>) -> bool {
        self.find(cx, id).is_some()
    }

    /// The accessibility label of an element: what a screen reader says, and what tests read.
    #[track_caller]
    pub fn label(&self, cx: &mut TestAppContext, id: impl Into<ElementId>) -> String {
        let id = id.into();
        let found = self
            .find(cx, id.clone())
            .unwrap_or_else(|| panic!("no element {id:?}"));
        found.label().unwrap_or_default().to_string()
    }

    /// Whether a checkbox is ticked.
    pub fn ticked(&self, cx: &mut TestAppContext, id: impl Into<ElementId>) -> bool {
        let found = self.find(cx, id).expect("a checkbox");
        found.checked().unwrap_or_default()
    }

    /// Frames until `done`, letting the app's background calls finish.
    #[track_caller]
    pub fn until(
        &self,
        cx: &mut TestAppContext,
        what: &str,
        done: impl Fn(&Self, &mut TestAppContext) -> bool,
    ) {
        let start = Instant::now();
        loop {
            self.frame(cx);
            if done(self, cx) {
                return;
            }
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "timed out: {what}"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[track_caller]
    pub fn wait_for(&self, cx: &mut TestAppContext, id: impl Into<ElementId>) {
        let id = id.into();
        self.until(cx, &format!("element {id:?}"), |bench, cx| {
            bench.has(cx, id.clone())
        });
    }

    pub fn resize(&self, cx: &mut TestAppContext, width: f32, height: f32) {
        cx.simulate_window_resize(self.window.into(), size(px(width), px(height)));
        self.frame(cx);
    }

    #[track_caller]
    pub fn click(&self, cx: &mut TestAppContext, id: impl Into<ElementId>) {
        let id = id.into();
        cx.update_window(self.window.into(), |_, window, cx| window.click(id, cx))
            .unwrap();
        self.frame(cx);
    }

    /// What `read` sees in the same turn as the click, before anything it started.
    pub fn right_after<T>(
        &self,
        cx: &mut TestAppContext,
        id: &'static str,
        read: impl FnOnce(&gpui_kit::App) -> T,
    ) -> T {
        self.until(cx, &format!("{id} can be pressed"), |bench, cx| {
            let found = bench.find(cx, id);
            found.is_some_and(|f| f.disabled() != Some(true))
        });
        cx.update_window(self.window.into(), |_, window, cx| {
            window.click(id, cx);
            read(cx)
        })
        .unwrap()
    }

    /// Clicks what closes the window.
    pub fn click_away(&self, cx: &mut TestAppContext, id: impl Into<ElementId>) {
        let id = id.into();
        cx.update_window(self.window.into(), |_, window, cx| window.click(id, cx))
            .unwrap();
        cx.run_until_parked();
    }

    /// Clicks once the element can be pressed: it may be waiting for an answer.
    #[track_caller]
    pub fn click_ready(&self, cx: &mut TestAppContext, id: &'static str) {
        self.until(cx, &format!("{id} can be pressed"), |bench, cx| {
            let found = bench.find(cx, id);
            found.is_some_and(|f| f.disabled() != Some(true))
        });
        self.click(cx, id);
    }

    /// Clicks, and tells whether `shown` is there before any answer comes back.
    pub fn click_shows(
        &self,
        cx: &mut TestAppContext,
        id: &'static str,
        shown: &'static str,
    ) -> bool {
        cx.update_window(self.window.into(), |_, window, cx| window.click(id, cx))
            .unwrap();
        cx.update_window(self.window.into(), |_, window, cx| window.render_frame(cx))
            .unwrap();
        let there = self.has(cx, shown);
        self.frame(cx);
        there
    }

    /// Turns the wheel over an element; negative goes down.
    pub fn scroll(&self, cx: &mut TestAppContext, id: &'static str, by: f32) {
        let delta = gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.), px(by)));
        cx.update_window(self.window.into(), |_, window, cx| {
            window.scroll(id, delta, cx)
        })
        .unwrap();
        self.frame(cx);
    }

    /// Sends a command, as its shortcut or menu item does.
    pub fn act(&self, cx: &mut TestAppContext, action: impl gpui_kit::Action) {
        cx.dispatch_action(self.window.into(), action);
        self.frame(cx);
    }

    /// Presses the window's close button; true when the window agrees to close.
    pub fn close(&self, cx: &mut TestAppContext) -> bool {
        let agreed =
            gpui_kit::VisualTestContext::from_window(self.window.into(), cx).simulate_close();
        if !agreed {
            self.frame(cx);
        }
        agreed
    }

    /// Presses a key where the focus is, e.g. "enter" or "cmd-k".
    pub fn press(&self, cx: &mut TestAppContext, key: &str) {
        cx.update_window(self.window.into(), |_, window, cx| window.press(key, cx))
            .unwrap();
        self.frame(cx);
    }

    /// The report's task lines on screen, by item id, in order of their task.
    pub fn rows(&self, cx: &mut TestAppContext) -> Vec<String> {
        let day = day_of_month(1);
        let ids = (0..10).map(|n| format!("m{n}|{day}"));
        ids.filter(|id| self.has(cx, crate::report_ui_tests::element("tick", id)))
            .collect()
    }

    /// Leaves `text` in a box as a keyboard still composing it does.
    pub fn compose(&self, cx: &mut TestAppContext, id: &'static str, text: &str) {
        self.type_through(cx, id, text, false);
    }

    /// Ends a composition with `text`.
    pub fn commit(&self, cx: &mut TestAppContext, id: &'static str, text: &str) {
        self.type_through(cx, id, text, true);
    }

    fn type_through(&self, cx: &mut TestAppContext, id: &'static str, text: &str, commit: bool) {
        cx.update_window(self.window.into(), |_, window, cx| {
            crate::widgets::ime::send(id, text, commit, window, cx)
        })
        .unwrap();
        self.frame(cx);
    }

    /// Replaces the text of a box.
    pub fn retype(&self, cx: &mut TestAppContext, id: impl Into<ElementId>, text: &str) {
        self.click(cx, id);
        self.act(cx, gpui_kit::component::input::SelectAll);
        self.type_text(cx, text);
    }

    pub fn type_text(&self, cx: &mut TestAppContext, text: &str) {
        cx.update_window(self.window.into(), |_, window, cx| window.input(text, cx))
            .unwrap();
        self.frame(cx);
    }
}
