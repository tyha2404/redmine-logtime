use logtime_config::{Paths, Problem, SettingsFile};
use logtime_core::Settings;

#[test]
fn a_damaged_file_is_never_overwritten() {
    let cases: [(&[u8], Problem); 3] = [
        (b"{broken json", Problem::Damaged),
        (&[0xff, 0xfe, 0x00], Problem::Damaged),
        (
            br#"{"schema": 2, "redmine_url": "https://kept.example.test"}"#,
            Problem::Newer,
        ),
    ];
    for (content, problem) in cases {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::under(dir.path());
        std::fs::create_dir_all(&paths.config).unwrap();
        std::fs::write(paths.settings_file(), content).unwrap();

        let file = SettingsFile::open(&paths).unwrap();
        assert_eq!(file.problem(), Some(problem));
        assert!(
            file.save(Settings::default()).is_err(),
            "{problem:?} must block saving"
        );
        assert_eq!(std::fs::read(paths.settings_file()).unwrap(), content);
    }
}
