//! Secrets: the Redmine API key and the Google Chat sign-in.
//!
//! They live in the OS keychain as one JSON item. Where no keychain is available they fall back to
//! `credentials.json` in the config folder. A file left by an older version is moved into the keychain.

use serde::{Deserialize, Serialize};

use crate::Paths;
use crate::vault::{FileVault, KeychainVault, Vault, VaultError};

#[derive(Default, Serialize, Deserialize)]
struct Secrets {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    api_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    google: Option<GoogleAuth>,
}

/// A Google sign-in with read-only Chat scopes. The client id/secret belong to the user's company.
#[derive(Clone, Serialize, Deserialize)]
pub struct GoogleAuth {
    pub client_id: String,
    pub client_secret: String,
    pub refresh_token: String,
    /// OIDC `sub`: the id Google Chat uses for this user's messages.
    pub user_id: String,
    pub email: String,
}

/// Where the secrets are kept, for the settings screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Storage {
    Keychain,
    File,
}

pub struct Credentials {
    vault: Box<dyn Vault>,
    storage: Storage,
    /// The file of an older version, still to be moved into the keychain.
    old_file: Option<FileVault>,
}

impl Credentials {
    /// The secrets that belong to these folders.
    pub fn for_paths(paths: &Paths) -> Self {
        let keychain = paths.installed.then(KeychainVault::open).flatten();
        Self::choose(
            keychain.map(|k| Box::new(k) as Box<dyn Vault>),
            FileVault::in_dir(&paths.config),
        )
    }

    /// A given vault as the keychain, for tests.
    pub fn with_vault(vault: impl Vault + 'static) -> Self {
        Self {
            vault: Box::new(vault),
            storage: Storage::Keychain,
            old_file: None,
        }
    }

    /// The keychain when there is one, else the file. A keychain that turns the app away stays
    /// chosen: the next use asks again, and nothing is written to the file instead.
    fn choose(keychain: Option<Box<dyn Vault>>, file: FileVault) -> Self {
        let fallback = |why: String| {
            tracing::warn!("Không dùng được keychain, lưu thông tin đăng nhập trong file: {why}");
            Self {
                vault: Box::new(file.clone()),
                storage: Storage::File,
                old_file: None,
            }
        };
        let Some(keychain) = keychain else {
            return fallback("không có keychain cho thư mục này".into());
        };
        let chosen = Self {
            vault: keychain,
            storage: Storage::Keychain,
            old_file: Some(file.clone()),
        };
        match chosen.read() {
            Ok(_) => chosen,
            Err(VaultError::Refused(why)) => {
                tracing::warn!("Keychain từ chối cho đọc: {why}");
                chosen
            }
            Err(VaultError::Unavailable(why)) => fallback(why),
        }
    }

    /// The stored document. An older version's file is moved into the keychain on the way, and only
    /// removed once the keychain holds the same content.
    fn read(&self) -> Result<Option<String>, VaultError> {
        if let Some(json) = self.vault.read()? {
            return Ok(Some(json));
        }
        let Some(file) = &self.old_file else {
            return Ok(None);
        };
        let Ok(Some(old)) = file.read() else {
            return Ok(None);
        };
        self.vault.write(&old)?;
        if self.vault.read()?.as_deref() != Some(&*old) {
            return Err(VaultError::Unavailable(
                "keychain không giữ đúng nội dung".into(),
            ));
        }
        match file.delete() {
            Ok(()) => tracing::info!("Đã chuyển thông tin đăng nhập từ file vào keychain"),
            Err(e) => tracing::warn!("Đã chuyển vào keychain nhưng chưa xoá được file cũ: {e}"),
        }
        Ok(Some(old))
    }

    pub fn storage(&self) -> Storage {
        self.storage
    }

    pub fn api_key(&self) -> Result<Option<String>, VaultError> {
        Ok(self.load()?.api_key.filter(|k| !k.trim().is_empty()))
    }

    pub fn set_api_key(&self, key: &str) -> Result<(), VaultError> {
        self.modify(|s| s.api_key = Some(key.trim().to_string()))
    }

    pub fn delete_api_key(&self) -> Result<(), VaultError> {
        self.modify(|s| s.api_key = None)
    }

    pub fn google(&self) -> Result<Option<GoogleAuth>, VaultError> {
        Ok(self.load()?.google)
    }

    pub fn set_google(&self, auth: Option<GoogleAuth>) -> Result<(), VaultError> {
        self.modify(|s| s.google = auth)
    }

    fn load(&self) -> Result<Secrets, VaultError> {
        match self.read()? {
            // Never put the parser's message here: it can quote the secret.
            Some(raw) => serde_json::from_str(&raw)
                .map_err(|_| VaultError::Refused("dữ liệu bị hỏng".into())),
            None => Ok(Secrets::default()),
        }
    }

    /// Changes one secret and keeps the others; removes the item once empty.
    fn modify(&self, change: impl FnOnce(&mut Secrets)) -> Result<(), VaultError> {
        let mut s = self.load()?;
        change(&mut s);
        if s.api_key.is_none() && s.google.is_none() {
            return self.vault.delete();
        }
        let json =
            serde_json::to_string_pretty(&s).map_err(|e| VaultError::Refused(e.to_string()))?;
        self.vault.write(&json)
    }
}

#[cfg(test)]
#[path = "secrets_tests.rs"]
mod tests;
