use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use std::path::Path;

use super::*;

/// A test or trial copy (`REDMINE_LOGTIME_HOME`) must never touch the installed app's keychain.
#[test]
fn a_moved_home_keeps_its_secrets_inside() {
    let dir = tempfile::tempdir().unwrap();
    let paths = crate::Paths::under(dir.path());
    std::fs::create_dir_all(&paths.config).unwrap();

    let creds = Credentials::for_paths(&paths);

    // Checked before anything is written, so a wrong answer cannot overwrite a real key.
    assert_eq!(creds.storage(), Storage::File);
    creds.set_api_key("trial-key").unwrap();
    assert!(
        fs::read_to_string(paths.config.join("credentials.json"))
            .unwrap()
            .contains("trial-key")
    );
}

#[test]
fn a_refused_keychain_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    file_only(dir.path()).set_api_key("file-key").unwrap();
    let vault = FakeKeychain::default();
    vault.refusing.store(true, Ordering::SeqCst);

    let creds = keychain(dir.path(), &vault);
    assert!(matches!(creds.api_key(), Err(VaultError::Refused(_))));
    assert!(matches!(
        creds.set_api_key("typed"),
        Err(VaultError::Refused(_))
    ));
    assert_eq!(creds.storage(), Storage::Keychain);
    assert!(
        fs::read_to_string(dir.path().join("credentials.json"))
            .unwrap()
            .contains("file-key")
    );

    // The user lets the app in and tries again.
    vault.refusing.store(false, Ordering::SeqCst);
    assert_eq!(creds.api_key().unwrap().as_deref(), Some("file-key"));

    // What the real keychain answers: "no" is told apart from "there is none".
    let why = || -> Box<dyn std::error::Error + Send + Sync> { "why".into() };
    let (denied, missing) = if cfg!(target_os = "macos") {
        (
            keyring::Error::PlatformFailure(why()),
            keyring::Error::NoStorageAccess(why()),
        )
    } else {
        (
            keyring::Error::NoStorageAccess(why()),
            keyring::Error::PlatformFailure(why()),
        )
    };
    assert!(matches!(
        KeychainVault::error(denied),
        VaultError::Refused(_)
    ));
    assert!(matches!(
        KeychainVault::error(missing),
        VaultError::Unavailable(_)
    ));
}

/// An in-memory keychain; `broken` answers every call with that kind of failure.
#[derive(Clone, Default)]
struct FakeKeychain {
    item: Arc<Mutex<Option<String>>>,
    broken: Option<fn() -> VaultError>,
    /// Set while the user has not let the app in; shared, so a test can change its mind.
    refusing: Arc<AtomicBool>,
}

impl Vault for FakeKeychain {
    fn read(&self) -> Result<Option<String>, VaultError> {
        if self.refusing.load(Ordering::SeqCst) {
            return Err(VaultError::Refused("the user said no".into()));
        }
        match self.broken {
            Some(failure) => Err(failure()),
            None => Ok(self.item.lock().unwrap().clone()),
        }
    }

    fn write(&self, json: &str) -> Result<(), VaultError> {
        if let Some(failure) = self.broken {
            return Err(failure());
        }
        *self.item.lock().unwrap() = Some(json.into());
        Ok(())
    }

    fn delete(&self) -> Result<(), VaultError> {
        *self.item.lock().unwrap() = None;
        Ok(())
    }
}

fn file_only(dir: &Path) -> Credentials {
    Credentials::choose(None, FileVault::in_dir(dir))
}

fn keychain(dir: &Path, vault: &FakeKeychain) -> Credentials {
    Credentials::choose(Some(Box::new(vault.clone())), FileVault::in_dir(dir))
}

#[test]
fn roundtrip_with_private_permissions() {
    let dir = tempfile::tempdir().unwrap();
    let creds = file_only(dir.path());

    assert_eq!(creds.api_key().unwrap(), None);
    creds.set_api_key("  abc123 ").unwrap();
    assert_eq!(creds.api_key().unwrap().as_deref(), Some("abc123"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(dir.path().join("credentials.json"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    creds.set_api_key("new").unwrap();
    assert_eq!(creds.api_key().unwrap().as_deref(), Some("new"));
    creds.delete_api_key().unwrap();
    assert_eq!(creds.api_key().unwrap(), None);
    assert!(!dir.path().join("credentials.json").exists());
}

#[test]
fn google_sign_in_and_api_key_are_kept_apart() {
    let dir = tempfile::tempdir().unwrap();
    let creds = file_only(dir.path());
    creds.set_api_key("key").unwrap();
    creds
        .set_google(Some(GoogleAuth {
            client_id: "cid".into(),
            client_secret: "cs".into(),
            refresh_token: "rt".into(),
            user_id: "42".into(),
            email: "a@congty.vn".into(),
        }))
        .unwrap();

    creds.delete_api_key().unwrap();
    assert_eq!(creds.google().unwrap().unwrap().refresh_token, "rt");
    creds.set_api_key("key2").unwrap();
    creds.set_google(None).unwrap();
    assert_eq!(creds.api_key().unwrap().as_deref(), Some("key2"));
    assert!(creds.google().unwrap().is_none());
}

#[test]
fn an_old_credentials_file_moves_into_the_keychain() {
    let dir = tempfile::tempdir().unwrap();
    file_only(dir.path()).set_api_key("old-key").unwrap();
    let vault = FakeKeychain::default();

    let creds = keychain(dir.path(), &vault);
    assert_eq!(creds.storage(), Storage::Keychain);
    assert_eq!(creds.api_key().unwrap().as_deref(), Some("old-key"));
    assert!(
        !dir.path().join("credentials.json").exists(),
        "file removed once moved"
    );
    assert!(
        vault
            .item
            .lock()
            .unwrap()
            .as_deref()
            .unwrap()
            .contains("old-key")
    );

    creds.delete_api_key().unwrap();
    assert!(vault.item.lock().unwrap().is_none());
}

#[test]
fn a_machine_without_a_keychain_uses_the_file() {
    let dir = tempfile::tempdir().unwrap();
    file_only(dir.path()).set_api_key("file-key").unwrap();
    let vault = FakeKeychain {
        broken: Some(|| VaultError::Unavailable("no secret service".into())),
        ..Default::default()
    };

    let creds = keychain(dir.path(), &vault);
    assert_eq!(creds.storage(), Storage::File);
    assert_eq!(creds.api_key().unwrap().as_deref(), Some("file-key"));
    assert!(dir.path().join("credentials.json").exists());
    assert_eq!(file_only(dir.path()).storage(), Storage::File);
}

#[test]
fn the_keychain_wins_over_a_leftover_file() {
    let dir = tempfile::tempdir().unwrap();
    file_only(dir.path()).set_api_key("stale").unwrap();
    let vault = FakeKeychain::default();
    *vault.item.lock().unwrap() = Some(r#"{"api_key":"current"}"#.into());

    assert_eq!(
        keychain(dir.path(), &vault).api_key().unwrap().as_deref(),
        Some("current")
    );
}
