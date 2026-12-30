use logtime_config::{Paths, log};

#[test]
fn the_log_holds_no_secret() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::under(dir.path());
    let file = paths.logs.join("redmine-logtime.log");
    std::fs::create_dir_all(&paths.logs).unwrap();
    // Already at the size limit, and two older files: the next line starts a new one.
    std::fs::write(&file, vec![b'x'; 2_000_000]).unwrap();
    std::fs::write(paths.logs.join("redmine-logtime.1.log"), "older").unwrap();
    std::fs::write(paths.logs.join("redmine-logtime.2.log"), "oldest").unwrap();

    log::init(&paths).unwrap();
    // Error texts of libraries can carry what was sent.
    tracing::warn!(
        "GET https://redmine.example.test/issues.json?key=0123456789abcdef0123456789abcdef01234567 failed, \
         Authorization: Bearer secret-bearer-token, X-Redmine-API-Key: fedcba9876543210fedcba9876543210fedcba98, \
         body {{\"refresh_token\":\"1//refresh-secret\",\"access\":\"ya29.access-secret\"}}"
    );
    // The crates that still use `log` land in the same file.
    ::log::warn!("from an older crate");

    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("from an older crate"), "{text}");
    assert!(
        text.contains("redmine.example.test/issues.json"),
        "the line itself is kept: {text}"
    );
    for secret in [
        "0123456789abcdef0123456789abcdef01234567",
        "secret-bearer-token",
        "fedcba9876543210fedcba9876543210fedcba98",
        "1//refresh-secret",
        "ya29.access-secret",
    ] {
        assert!(!text.contains(secret), "{secret} in {text}");
    }
    assert_eq!(
        std::fs::read(paths.logs.join("redmine-logtime.1.log"))
            .unwrap()
            .len(),
        2_000_000
    );
    assert_eq!(
        std::fs::read_to_string(paths.logs.join("redmine-logtime.2.log")).unwrap(),
        "older"
    );
    assert!(
        !paths.logs.join("redmine-logtime.3.log").exists(),
        "three files are kept"
    );
}
