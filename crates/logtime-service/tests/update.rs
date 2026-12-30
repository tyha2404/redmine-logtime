//! New versions: what is announced, and that only a signed file replaces the app.
//! The fixtures are signed with a key made for these tests; the secret half was thrown away.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use logtime_config::{Credentials, MemoryVault, Paths};
use logtime_service::Service;
use logtime_service::update::{Source, Target};
use serde_json::Value;
use wiremock::matchers::path;
use wiremock::{Mock, MockServer, ResponseTemplate};

const MAC: &str = "Redmine-Logtime_9.9.9_macos-universal.tar.gz";
const DEB: &str = "redmine-logtime_9.9.9_amd64.deb";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fixture(name: &str) -> Vec<u8> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/update");
    std::fs::read(folder.join(name)).expect("fixture")
}

/// The released manifest, with its files on `server`.
fn manifest(server: &MockServer) -> Value {
    let text = String::from_utf8(fixture("latest.json")).unwrap();
    let released = "https://github.com/example/redmine-logtime/releases/download/v9.9.9";
    serde_json::from_str(&text.replace(released, &server.uri())).unwrap()
}

async fn serve(server: &MockServer, at: &str, answer: ResponseTemplate) {
    let mock = Mock::given(path(at)).respond_with(answer);
    mock.mount(server).await;
}

async fn serve_manifest(server: &MockServer, manifest: Value) {
    let answer = ResponseTemplate::new(200).set_body_json(manifest);
    serve(server, "/latest.json", answer).await;
}

fn source(server: &MockServer, current: &str, platform: &str, target: Option<Target>) -> Source {
    Source {
        manifest: format!("{}/latest.json", server.uri()),
        releases: format!("{}/releases/latest", server.uri()),
        public_key: String::from_utf8(fixture("test.key.pub")).unwrap(),
        current: current.into(),
        platform: platform.into(),
        target,
    }
}

fn service(home: &Path, source: Source) -> Service {
    let credentials = Credentials::with_vault(MemoryVault::default());
    let service = Service::with_credentials(Paths::under(home), credentials).unwrap();
    service.with_updates(source)
}

fn package(command: &str) -> Option<Target> {
    Some(Target::Package {
        command: vec![command.into()],
        program: "/usr/bin/redmine-logtime".into(),
    })
}

#[tokio::test]
async fn reads_the_released_manifest() {
    let home = tempfile::tempdir().unwrap();
    let server = MockServer::start().await;
    serve_manifest(&server, manifest(&server)).await;
    let app = |current: &str, platform: &str, target| {
        service(home.path(), source(&server, current, platform, target))
    };

    let found = app("0.12.0", "linux-x86_64-deb", package("true"));
    let found = found.new_version().await.unwrap().expect("a newer version");
    assert_eq!(found.version, "9.9.9");
    assert_eq!(found.notes.as_deref(), Some("- Giao diện mới"));
    let download = found.download.expect("a file for this machine");
    assert_eq!(download.url, format!("{}/{DEB}", server.uri()));

    let bundle = Some(Target::Bundle("/Applications/Redmine Logtime.app".into()));
    let mac = app("0.12.0", "darwin-aarch64-app", bundle.clone());
    let mac = mac.new_version().await.unwrap().unwrap().download.unwrap();
    assert_eq!(mac.url, format!("{}/{MAC}", server.uri()));

    // The same version, or an older one, is nothing new.
    for current in ["9.9.9", "10.0.0"] {
        let app = app(current, "linux-x86_64-deb", package("true"));
        assert_eq!(app.new_version().await.unwrap(), None, "{current}");
    }
    // No file for this machine, or a copy that was never installed: known, not installable.
    for (platform, target) in [
        ("linux-riscv64-deb", package("true")),
        ("linux-x86_64-deb", None),
    ] {
        let found = app("0.12.0", platform, target).new_version().await;
        let found = found.unwrap().expect("known");
        assert_eq!((found.version.as_str(), found.download), ("9.9.9", None));
    }
}

#[tokio::test]
async fn without_a_manifest_the_release_list_is_asked() {
    let home = tempfile::tempdir().unwrap();
    let server = MockServer::start().await;
    let app = || {
        let source = source(&server, "0.12.0", "linux-x86_64-deb", package("true"));
        service(home.path(), source)
    };
    // Neither answers: there is no release yet.
    assert_eq!(app().new_version().await.unwrap(), None);

    let answer =
        ResponseTemplate::new(200).set_body_json(serde_json::json!({"tag_name": "v1.2.3"}));
    serve(&server, "/releases/latest", answer).await;
    let found = app().new_version().await.unwrap().expect("a newer version");
    assert_eq!((found.version.as_str(), found.download), ("1.2.3", None));

    let mut offline = source(&server, "0.12.0", "linux-x86_64-deb", None);
    offline.manifest = "http://127.0.0.1:9/latest.json".into();
    offline.releases = "http://127.0.0.1:9/releases".into();
    let failure = service(home.path(), offline)
        .new_version()
        .await
        .unwrap_err();
    assert!(failure.message.contains("mạng"), "{}", failure.message);
}

/// An installed app that says which version it is.
fn installed_app(folder: &Path) -> PathBuf {
    let app = folder.join("Redmine Logtime.app");
    std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
    std::fs::write(app.join("Contents/MacOS/redmine-logtime"), "old").unwrap();
    app
}

fn program(app: &Path) -> String {
    std::fs::read_to_string(app.join("Contents/MacOS/redmine-logtime")).unwrap()
}

fn names(folder: &Path) -> Vec<String> {
    let entries = std::fs::read_dir(folder).unwrap();
    let names = entries.map(|e| e.unwrap().file_name().into_string().unwrap());
    names.collect()
}

#[tokio::test]
async fn only_a_signed_file_is_installed() {
    let home = tempfile::tempdir().unwrap();
    let apps = tempfile::tempdir().unwrap();
    let app = installed_app(apps.path());
    let good = fixture(MAC);
    let mut changed = good.clone();
    changed[40] ^= 1;
    let half = good[..good.len() / 2].to_vec();

    // Changed on the way, cut off, and gone: the app stays as it is, with nothing left behind.
    let bad = [
        ResponseTemplate::new(200).set_body_bytes(changed),
        ResponseTemplate::new(200).set_body_bytes(half),
        ResponseTemplate::new(404),
    ];
    for answer in bad {
        let server = MockServer::start().await;
        serve_manifest(&server, manifest(&server)).await;
        serve(&server, &format!("/{MAC}"), answer).await;
        let target = Some(Target::Bundle(app.clone()));
        let service = service(
            home.path(),
            source(&server, "0.12.0", "darwin-aarch64-app", target),
        );
        let release = service.new_version().await.unwrap().unwrap();
        let failure = service.install_version(&release, |_| {}).await.unwrap_err();
        assert!(
            failure.message.contains("Bản đang dùng"),
            "{}",
            failure.message
        );
        assert_eq!(program(&app), "old");
        assert_eq!(names(apps.path()), ["Redmine Logtime.app"]);
    }

    let server = MockServer::start().await;
    serve_manifest(&server, manifest(&server)).await;
    let answer = ResponseTemplate::new(200).set_body_bytes(good);
    serve(&server, &format!("/{MAC}"), answer).await;
    let target = Some(Target::Bundle(app.clone()));
    let service = service(
        home.path(),
        source(&server, "0.12.0", "darwin-aarch64-app", target),
    );
    let release = service.new_version().await.unwrap().unwrap();

    // An older signed file under a newer number is not that version.
    let mut renamed = release.clone();
    renamed.version = "10.0.0".into();
    let refused = service.install_version(&renamed, |_| {}).await;
    assert_eq!(refused.unwrap_err().kind, "update_signature");
    assert_eq!(program(&app), "old");

    let seen = Mutex::new(Vec::new());
    let progress = |share| seen.lock().unwrap().push(share);
    service.install_version(&release, progress).await.unwrap();
    assert!(program(&app).contains("echo 9.9.9"), "{}", program(&app));
    assert_eq!(names(apps.path()), ["Redmine Logtime.app"]);
    assert_eq!(seen.lock().unwrap().last(), Some(&1.0));
}

#[tokio::test]
async fn a_package_goes_to_the_system_installer() {
    let home = tempfile::tempdir().unwrap();
    let server = MockServer::start().await;
    serve_manifest(&server, manifest(&server)).await;
    let answer = ResponseTemplate::new(200).set_body_bytes(fixture(DEB));
    serve(&server, &format!("/{DEB}"), answer).await;
    // Stands in for `pkexec dpkg -i`: keeps what it was given.
    let installer = home.path().join("installer");
    let kept = home.path().join("kept.deb");
    let script = format!("#!/bin/sh\ncp \"$1\" '{}'\n", kept.display());
    install_script(&installer, &script);

    let install = |command: &str| {
        let source = source(&server, "0.12.0", "linux-x86_64-deb", package(command));
        let service = service(home.path(), source);
        async move {
            let release = service.new_version().await.unwrap().unwrap();
            service.install_version(&release, |_| {}).await
        }
    };
    // The user closed the password dialog.
    let failure = install("false").await.unwrap_err();
    assert_eq!(failure.kind, "update_install");
    install(&installer.to_string_lossy()).await.unwrap();
    assert_eq!(std::fs::read(kept).unwrap(), fixture(DEB));
}

/// Writes a program from another process: were it written here, a process started meanwhile by
/// another test would hold it open, and running it would fail with "text file busy".
fn install_script(file: &std::path::Path, script: &str) {
    let source = file.with_extension("source");
    std::fs::write(&source, script).expect("script");
    let copied = std::process::Command::new("/bin/sh")
        .args(["-c", "cp \"$1\" \"$2\" && chmod 755 \"$2\"", "sh"])
        .args([source.as_path(), file])
        .status();
    assert!(copied.expect("sh").success());
}

/// The version in Cargo.toml.
fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

fn run(command: &mut std::process::Command) -> String {
    let output = command.current_dir(root()).output().expect("starts");
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{command:?}: {error}");
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// The package this system makes, around a program that is already there.
#[test]
fn release_assets_keep_their_names() {
    use std::process::Command;
    let out = tempfile::tempdir().unwrap();
    let mac = cfg!(target_os = "macos");
    let (script, program) = match mac {
        true => ("scripts/package-macos.sh", "/usr/bin/true"),
        false => ("scripts/package-deb.sh", "/bin/true"),
    };
    run(Command::new(root().join(script))
        .args(["--program", program])
        .env("LOGTIME_PUBLISH_DIR", out.path()));
    let version = version();
    let asset = match mac {
        true => format!("Redmine-Logtime_{version}_macos-universal.tar.gz"),
        false => {
            let arch = run(Command::new("dpkg").arg("--print-architecture"));
            format!("redmine-logtime_{version}_{}.deb", arch.trim())
        }
    };
    let file = out.path().join(&asset);
    assert!(file.is_file(), "{asset}");

    if mac {
        let listed = run(Command::new("tar").arg("-tzf").arg(&file));
        let outside = |line: &&str| !line.starts_with("Redmine Logtime.app/");
        assert_eq!(listed.lines().find(outside), None);
        let app = out.path().join("macos/Redmine Logtime.app");
        run(Command::new("codesign").arg("--verify").arg(&app));
        assert!(app.join("Contents/MacOS/redmine-logtime").is_file());
        assert!(app.join("Contents/Resources/icon.icns").is_file());
        let plist = std::fs::read_to_string(app.join("Contents/Info.plist")).unwrap();
        for wanted in [
            "<string>app.redmine-logtime.desktop</string>",
            "<string>redmine-logtime</string>",
            "<string>11.0</string>",
            &format!("<string>{version}</string>"),
        ] {
            assert!(plist.contains(wanted), "{wanted}");
        }
    } else {
        let field = |name| run(Command::new("dpkg-deb").arg("-f").arg(&file).arg(name));
        assert_eq!(field("Package").trim(), "redmine-logtime");
        assert_eq!(field("Version").trim(), version);
        // What `dpkg -i` over 0.11 can count on: all of it came with webkit2gtk and gtk3.
        let depends = field("Depends");
        let old = "libc6 libgcc-s1 libfontconfig1 libfreetype6 libx11-6 libx11-xcb1 libxcb1 libxkbcommon0 libwayland-client0";
        for one in depends.trim().split(", ") {
            assert!(old.split(' ').any(|o| o == one), "{one}");
        }
        let listed = run(Command::new("dpkg-deb").arg("-c").arg(&file));
        for wanted in [
            "/usr/bin/redmine-logtime",
            "/usr/lib/redmine-logtime/libxkbcommon-x11.so.0",
            "/usr/lib/redmine-logtime/libxcb-xkb.so.1",
            "/usr/share/doc/redmine-logtime/copyright",
        ] {
            assert!(listed.contains(wanted), "{wanted}");
        }
    }

    // The manifest of a release points at the same names.
    for name in [
        format!("Redmine-Logtime_{version}_macos-universal.tar.gz"),
        format!("redmine-logtime_{version}_amd64.deb"),
    ] {
        std::fs::write(out.path().join(format!("{name}.sig")), "signature").unwrap();
    }
    let tag = format!("v{version}");
    run(Command::new(root().join("scripts/ci/latest-json.sh"))
        .args([&tag, "example/redmine-logtime"])
        .arg(out.path()));
    let manifest = std::fs::read(out.path().join("latest.json")).unwrap();
    let manifest: Value = serde_json::from_slice(&manifest).unwrap();
    let url = |platform: &str| {
        manifest["platforms"][platform]["url"]
            .as_str()
            .unwrap()
            .to_string()
    };
    assert!(url("darwin-aarch64-app").ends_with(&format!(
        "/{tag}/Redmine-Logtime_{version}_macos-universal.tar.gz"
    )));
    assert!(
        url("linux-x86_64-deb").ends_with(&format!("/{tag}/redmine-logtime_{version}_amd64.deb"))
    );
}
