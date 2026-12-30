use std::path::Path;

use ai_bridge::memory::Memory;
use ai_bridge::profile::Profile;
use logtime_config::{Credentials, MemoryVault, Paths, Vault};
use logtime_service::Service;
use serde_json::Value;

#[test]
fn the_folders_are_those_of_the_old_app() {
    let paths = Paths::resolve().unwrap();
    let id = "app.redmine-logtime.desktop";
    assert_eq!(paths.config, dirs::config_dir().unwrap().join(id));
    assert_eq!(paths.data, dirs::data_dir().unwrap().join(id));
    let logs = if cfg!(target_os = "macos") {
        dirs::home_dir().unwrap().join("Library/Logs").join(id)
    } else {
        dirs::data_dir().unwrap().join(id).join("logs")
    };
    assert_eq!(paths.logs, logs);
    assert!(paths.installed, "the installed app uses the keychain");
}

#[test]
fn data_of_the_old_app_opens() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/v0.11");
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::under(dir.path());
    std::fs::create_dir_all(&paths.config).unwrap();
    std::fs::create_dir_all(&paths.data).unwrap();
    // The names the old app used, spelled out: a renamed file would lose the user's data.
    std::fs::copy(
        fixtures.join("settings.json"),
        paths.config.join("settings.json"),
    )
    .unwrap();
    let sql = std::fs::read_to_string(fixtures.join("logtime.sql")).unwrap();
    rusqlite::Connection::open(paths.data.join("logtime.db"))
        .unwrap()
        .execute_batch(&sql)
        .unwrap();
    let vault = MemoryVault::default();
    vault
        .write(r#"{"api_key":"0123456789abcdef0123456789abcdef01234567"}"#)
        .unwrap();

    let service = Service::with_credentials(paths, Credentials::with_vault(vault)).unwrap();

    assert!(service.is_configured());
    assert_eq!(service.settings_problem(), None);
    assert!(service.history_problem().is_none());
    let settings = service.settings();
    assert_eq!(settings.redmine_url, "https://redmine.example.test");
    assert_eq!(settings.hours_per_day, 7.5);
    assert_eq!(settings.leave_types[0].project_id, 108);
    assert_eq!(settings.recurring[0].issue_id, 42);

    let store = service.store().unwrap();
    let batches = store.list_batches(50).unwrap();
    assert_eq!((batches.len(), batches[0].ops.len()), (1, 1));
    let memory: Memory = store.get_json("task_memory").unwrap().unwrap();
    assert_eq!(memory.len(), 1);
    let profile: Profile = store.get_json("profile").unwrap().unwrap();
    assert_eq!(profile.user_notes, "ghi chú giả");
    let report: Value = store.get_json("last_report").unwrap().unwrap();
    assert_eq!(report["text"], "- Sửa feedback công nợ");
}
