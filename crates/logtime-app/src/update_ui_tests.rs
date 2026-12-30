//! A new version: announced once, installed when nothing is running, or by the install command.

use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui_kit::TestAppContext;
use logtime_service::update::{INSTALL_COMMAND, Source, Target};
use serde_json::{Value, json};

use crate::report_ui_tests::{analysis, machine, redmine, write_report};
use crate::test_support::{FakeTray, Redmine};
use crate::tray::Pick;

const MAC: &str = "Redmine-Logtime_9.9.9_macos-universal.tar.gz";

fn fixture(name: &str) -> Vec<u8> {
    let folder = "../logtime-service/tests/fixtures/update";
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join(folder);
    std::fs::read(folder.join(name)).expect("fixture")
}

/// Where the releases are, and an installed app to replace.
struct Releases {
    server: Redmine,
    apps: tempfile::TempDir,
}

impl Releases {
    fn new() -> Self {
        let apps = tempfile::tempdir().unwrap();
        let program = apps.path().join("Redmine Logtime.app/Contents/MacOS");
        std::fs::create_dir_all(&program).unwrap();
        std::fs::write(program.join("redmine-logtime"), "old").unwrap();
        // Any server does: this one answers on the app's runtime.
        let server = Redmine::start();
        Self { server, apps }
    }

    /// Version 9.9.9 is out, with or without files for this machine.
    fn publish(&self, signed: bool) {
        let text = String::from_utf8(fixture("latest.json")).unwrap();
        let released = "https://github.com/example/redmine-logtime/releases/download/v9.9.9";
        let text = text.replace(released, &self.server.url());
        let mut manifest: Value = serde_json::from_str(&text).unwrap();
        if !signed {
            manifest["platforms"] = json!({});
        }
        self.server.answer("/latest.json", 200, manifest);
        self.server.file(&format!("/{MAC}"), fixture(MAC));
    }

    fn app(&self) -> PathBuf {
        self.apps.path().join("Redmine Logtime.app")
    }

    fn program(&self) -> String {
        // Not there for the moment one app takes the place of the other.
        let program = self.app().join("Contents/MacOS/redmine-logtime");
        std::fs::read_to_string(program).unwrap_or_default()
    }

    fn source(&self) -> Source {
        let url = self.server.url();
        Source {
            manifest: format!("{url}/latest.json"),
            releases: format!("{url}/releases/latest"),
            public_key: String::from_utf8(fixture("test.key.pub")).unwrap(),
            current: "0.12.0".into(),
            platform: "darwin-aarch64-app".into(),
            target: Some(Target::Bundle(self.app())),
        }
    }
}

#[gpui_kit::test]
async fn a_new_version_is_announced_once(cx: &mut TestAppContext) {
    let redmine = redmine();
    redmine.ledger();
    let releases = Releases::new();
    let bench = machine(&redmine).with_updates(releases.source()).open(cx);
    // Nothing is out yet.
    bench.click(cx, "nav-settings");
    bench.click(cx, "settings-tab-app");
    bench.until(cx, "the first look is over", |b, cx| {
        b.has(cx, "update-state") && b.label(cx, "update-state").contains("mới nhất")
    });
    assert!(!bench.has(cx, "nav-update") && !bench.has(cx, "status-update"));

    // It is out: the app finds it by itself, a few hours later.
    releases.publish(true);
    cx.executor()
        .advance_clock(Duration::from_secs(6 * 60 * 60 + 1));
    bench.wait_for(cx, "nav-update");
    assert_eq!(
        bench.label(cx, "nav-update"),
        "Có bản 9.9.9, bấm để cập nhật"
    );
    assert!(bench.label(cx, "status-update").contains("Có bản 9.9.9"));
    bench.wait_for(cx, "update-toast");
    bench.click(cx, "update-toast");
    bench.wait_for(cx, "update-install");
    assert_eq!(bench.label(cx, "update-notes"), "- Giao diện mới");
    bench.click(cx, "update-later");
    assert!(!bench.has(cx, "update-install"));

    // Looking again finds the same one: the marks stay, the notice does not come back.
    bench.click_ready(cx, "settings-check-update");
    bench.until(cx, "the second look is over", |b, cx| {
        b.label(cx, "update-state").contains("Có bản 9.9.9")
    });
    assert!(!bench.has(cx, "update-toast"));
    bench.click(cx, "status-update");
    bench.wait_for(cx, "update-install");
    assert_eq!(releases.program(), "old", "nothing before the user agrees");
}

#[gpui_kit::test]
async fn an_update_waits_for_writes(cx: &mut TestAppContext) {
    let redmine = redmine();
    let ledger = redmine.ledger();
    let releases = Releases::new();
    releases.publish(true);
    let tray = FakeTray::default();
    let bench = machine(&redmine)
        .with_agent(&analysis(Some(42)), 2)
        .with_updates(releases.source())
        .with_tray(&tray)
        .open_sized(cx, 1280., 1200.);
    let restarted = cx.expect_restart();
    bench.wait_for(cx, "nav-update");
    write_report(&bench, cx);
    bench.click(cx, "report-analyze");
    bench.until(cx, "the agent runs", |_, cx| {
        cx.update(|cx| crate::model::service(cx).ai_running())
    });
    bench.click(cx, "nav-update");
    bench.click(cx, "update-install");
    bench.wait_for(cx, "update-error");
    assert!(
        bench
            .label(cx, "update-error")
            .contains("AI đang phân tích")
    );
    bench.click(cx, "update-later");

    // A write that goes on after its window was closed.
    bench.wait_for(cx, "report-summary");
    bench.click_ready(cx, "report-write");
    bench.wait_for(cx, "write-confirm");
    bench.click(cx, "write-ack");
    ledger.slow(Duration::from_millis(2500));
    bench.click_ready(cx, "write-confirm");
    assert!(!bench.close(cx));
    bench.click_away(cx, "quit-leave");
    tray.pick(Pick::Open, cx);
    let bench = bench.reopened(cx);
    bench.click(cx, "nav-update");
    bench.click(cx, "update-install");
    bench.wait_for(cx, "update-error");
    assert!(
        bench
            .label(cx, "update-error")
            .contains("Đang ghi lên Redmine")
    );
    assert_eq!(releases.program(), "old");

    // Both are over: it installs, then starts again from the same place.
    bench.until(cx, "the write ends", |_, _| ledger.entries().len() == 1);
    bench.until(cx, "it can be installed", |bench, cx| {
        if bench.has(cx, "update-error") {
            bench.click(cx, "update-install");
        }
        releases.program().contains("9.9.9")
    });
    let (path, _) = restarted.await.expect("a restart");
    assert_eq!(path, Some(releases.app()));
}

#[gpui_kit::test]
async fn unsaved_settings_are_not_lost_to_an_update(cx: &mut TestAppContext) {
    let redmine = redmine();
    redmine.ledger();
    let releases = Releases::new();
    releases.publish(true);
    let bench = machine(&redmine).with_updates(releases.source()).open(cx);
    bench.wait_for(cx, "nav-update");
    bench.click(cx, "nav-settings");
    bench.click(cx, "settings-tab-app");
    bench.click(cx, "settings-start-at-login");
    bench.wait_for(cx, "update-toast");
    bench.click(cx, "nav-update");
    bench.until(cx, "the notice goes with it", |b, cx| {
        !b.has(cx, "update-toast")
    });
    bench.click(cx, "update-install");
    assert!(bench.label(cx, "update-error").contains("chưa lưu"));
    assert_eq!(releases.program(), "old");
}

#[gpui_kit::test]
async fn the_install_command_is_the_fallback(cx: &mut TestAppContext) {
    let redmine = redmine();
    redmine.ledger();
    let releases = Releases::new();
    releases.publish(false);
    let bench = machine(&redmine)
        .with_updates(releases.source())
        .open_sized(cx, 1280., 1200.);
    bench.wait_for(cx, "status-update");
    bench.click(cx, "status-update");
    assert!(
        !bench.has(cx, "update-install"),
        "it cannot install this one"
    );
    bench.wait_for(cx, "update-command");
    assert!(
        bench
            .label(cx, "update-state")
            .contains("không tự cài được")
    );
    assert_eq!(bench.label(cx, "update-command"), INSTALL_COMMAND);
    bench.click(cx, "update-copy");
    let copied = cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some(INSTALL_COMMAND));

    // Offline: it says so, and the command is still there.
    let mut offline = releases.source();
    offline.manifest = "http://127.0.0.1:9/latest.json".into();
    offline.releases = "http://127.0.0.1:9/releases".into();
    let bench = machine(&redmine)
        .with_updates(offline)
        .open_sized(cx, 1280., 1200.);
    bench.click(cx, "nav-settings");
    bench.click(cx, "settings-tab-app");
    bench.wait_for(cx, "update-error");
    assert!(bench.label(cx, "update-error").contains("Kiểm tra mạng"));
    assert_eq!(bench.label(cx, "update-command"), INSTALL_COMMAND);
}

#[gpui_kit::test]
async fn a_broken_download_can_be_tried_again(cx: &mut TestAppContext) {
    let redmine = redmine();
    redmine.ledger();
    let releases = Releases::new();
    // The file is cut off the first time.
    let half = fixture(MAC)[..300].to_vec();
    releases.server.file_once(&format!("/{MAC}"), half);
    releases.publish(true);
    let bench = machine(&redmine).with_updates(releases.source()).open(cx);
    let restarted = cx.expect_restart();
    bench.wait_for(cx, "nav-update");
    bench.click(cx, "nav-update");
    bench.click(cx, "update-install");
    bench.wait_for(cx, "update-error");
    assert!(bench.label(cx, "update-error").contains("không cài"));
    assert_eq!(bench.label(cx, "update-install"), "Thử lại");
    assert_eq!(releases.program(), "old");
    bench.click(cx, "update-install");
    bench.until(cx, "it is installed", |_, _| {
        releases.program().contains("9.9.9")
    });
    bench.frame(cx);
    assert!(restarted.await.is_ok());
}
