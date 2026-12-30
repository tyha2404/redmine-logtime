//! "Mở cùng máy" writes the same login item as the 0.11 app, so either one can turn it off.
//! One test only: it moves HOME, which belongs to the whole process.

use logtime_config::{Credentials, MemoryVault, Paths};
use logtime_core::Settings;
use logtime_service::Service;

#[test]
fn autostart_matches_the_old_app() {
    let home = tempfile::tempdir().unwrap();
    // SAFETY: the only test of this process, and nothing else runs yet.
    unsafe { std::env::set_var("HOME", home.path()) };
    let folder = match cfg!(target_os = "macos") {
        true => "Library/LaunchAgents",
        false => ".config/autostart",
    };
    let folder = home.path().join(folder);
    std::fs::create_dir_all(folder.parent().unwrap()).unwrap();
    let file = folder.join(match cfg!(target_os = "macos") {
        true => "Redmine Logtime.plist",
        false => "Redmine Logtime.desktop",
    });

    let open = |installed| {
        let mut paths = Paths::under(&home.path().join("app"));
        paths.installed = installed;
        let credentials = Credentials::with_vault(MemoryVault::default());
        Service::with_credentials(paths, credentials).unwrap()
    };
    let service = open(true);
    let choose = |start_at_login| {
        let settings = Settings {
            start_at_login,
            ..service.settings()
        };
        service.save_settings(settings).unwrap();
        service.apply_start_at_login().unwrap();
    };
    choose(true);
    let item = std::fs::read_to_string(&file).expect("the login item");
    let exe = std::env::current_exe().unwrap().canonicalize().unwrap();
    assert!(item.contains(&*exe.to_string_lossy()), "{item}");
    assert!(item.contains("--hidden"), "{item}");
    if cfg!(target_os = "macos") {
        assert!(item.contains("<string>Redmine Logtime</string>"), "{item}");
    } else {
        assert!(item.contains("Name=Redmine Logtime"), "{item}");
    }
    choose(false);
    assert!(!file.exists());
    choose(false);

    // A trial copy with the same choice changes nothing on this machine.
    let trial = open(false);
    let settings = Settings {
        start_at_login: true,
        ..trial.settings()
    };
    trial.save_settings(settings).unwrap();
    trial.apply_start_at_login().unwrap();
    assert!(!file.exists());
}
