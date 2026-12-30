use logtime_config::{Paths, SettingsFile};
use logtime_core::Settings;

#[test]
fn settings_survive_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::under(dir.path());

    let first = SettingsFile::open(&paths).unwrap();
    assert_eq!(first.settings(), Settings::default());
    let mine = Settings {
        redmine_url: "https://redmine.example.test".into(),
        hours_per_day: 7.5,
        reminder_time: "16:45".into(),
        ..Settings::default()
    };
    first.save(mine.clone()).unwrap();
    assert_eq!(first.settings(), mine);

    let reopened = SettingsFile::open(&paths).unwrap();
    assert_eq!(reopened.settings(), mine);
    assert_eq!(reopened.problem(), None);
}
