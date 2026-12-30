//! The places that can hold the secrets: the OS keychain, a private file, or memory (tests).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::{APP_ID, files};

const ACCOUNT: &str = "credentials";

/// Why a vault could not be used.
#[derive(Debug)]
pub enum VaultError {
    /// No keychain on this machine: the private file is used instead.
    Unavailable(String),
    /// It is there but did not let the app in, or its content is unreadable.
    Refused(String),
}

impl std::fmt::Display for VaultError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unavailable(why) | Self::Refused(why) => f.write_str(why),
        }
    }
}

/// A place that holds the secrets as one JSON document.
pub trait Vault: Send + Sync {
    fn read(&self) -> Result<Option<String>, VaultError>;
    fn write(&self, json: &str) -> Result<(), VaultError>;
    fn delete(&self) -> Result<(), VaultError>;
}

/// A vault that only lives as long as the program, for tests.
#[derive(Clone, Default)]
pub struct MemoryVault(Arc<Mutex<Option<String>>>);

impl Vault for MemoryVault {
    fn read(&self) -> Result<Option<String>, VaultError> {
        Ok(self.0.lock().unwrap_or_else(|e| e.into_inner()).clone())
    }

    fn write(&self, json: &str) -> Result<(), VaultError> {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(json.into());
        Ok(())
    }

    fn delete(&self) -> Result<(), VaultError> {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = None;
        Ok(())
    }
}

/// The same item the 0.11 app used.
pub(crate) struct KeychainVault(keyring::Entry);

impl KeychainVault {
    pub(crate) fn open() -> Option<Self> {
        keyring::Entry::new(APP_ID, ACCOUNT).ok().map(Self)
    }

    /// macOS answers `PlatformFailure` when it turns the app away and `NoStorageAccess` when there
    /// is no usable keychain; the Secret Service does it the other way round.
    pub(crate) fn error(e: keyring::Error) -> VaultError {
        let refused = if cfg!(target_os = "macos") {
            matches!(e, keyring::Error::PlatformFailure(_))
        } else {
            matches!(e, keyring::Error::NoStorageAccess(_))
        };
        if refused {
            VaultError::Refused(e.to_string())
        } else {
            VaultError::Unavailable(e.to_string())
        }
    }
}

impl Vault for KeychainVault {
    fn read(&self) -> Result<Option<String>, VaultError> {
        match self.0.get_password() {
            Ok(s) => Ok(Some(s)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(Self::error(e)),
        }
    }

    fn write(&self, json: &str) -> Result<(), VaultError> {
        self.0.set_password(json).map_err(Self::error)
    }

    fn delete(&self) -> Result<(), VaultError> {
        match self.0.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(Self::error(e)),
        }
    }
}

/// `credentials.json` in the config folder, 0600.
#[derive(Clone)]
pub(crate) struct FileVault {
    pub(crate) path: PathBuf,
}

impl FileVault {
    pub(crate) fn in_dir(config_dir: &Path) -> Self {
        Self {
            path: config_dir.join("credentials.json"),
        }
    }
}

impl Vault for FileVault {
    fn read(&self) -> Result<Option<String>, VaultError> {
        let failed = |e: io::Error| VaultError::Refused(e.to_string());
        match fs::read_to_string(&self.path) {
            Ok(raw) => {
                restrict(&self.path).map_err(failed)?;
                Ok(Some(raw))
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(failed(e)),
        }
    }

    fn write(&self, json: &str) -> Result<(), VaultError> {
        files::replace(&self.path, json.as_bytes()).map_err(|e| VaultError::Refused(e.to_string()))
    }

    fn delete(&self) -> Result<(), VaultError> {
        match fs::remove_file(&self.path) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => {
                Err(VaultError::Refused(e.to_string()))
            }
            _ => Ok(()),
        }
    }
}

/// Tightens permissions if someone loosened them.
fn restrict(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        if fs::metadata(path)?.permissions().mode() & 0o777 != 0o600 {
            fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
        }
    }
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}
