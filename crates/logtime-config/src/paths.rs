//! Where everything lives: the same folders as the 0.11 (Tauri) app.

use std::path::{Path, PathBuf};

/// The identifier of the installed app; folders and the keychain entry are named after it.
pub const APP_ID: &str = "app.redmine-logtime.desktop";

#[derive(Debug, Clone)]
pub struct Paths {
    pub config: PathBuf,
    pub data: PathBuf,
    pub logs: PathBuf,
    /// The folders of the installed app. Anything else (a test, a trial copy) keeps its secrets
    /// in its own folder and leaves the keychain alone.
    pub installed: bool,
}

impl Paths {
    /// Everything under one folder, for tests and `REDMINE_LOGTIME_HOME`.
    pub fn under(root: &Path) -> Self {
        Self {
            config: root.join("config"),
            data: root.join("data"),
            logs: root.join("logs"),
            installed: false,
        }
    }

    /// The folders of the installed app, or everything under `REDMINE_LOGTIME_HOME` when set.
    pub fn resolve() -> Option<Self> {
        if let Some(root) = std::env::var_os("REDMINE_LOGTIME_HOME").filter(|v| !v.is_empty()) {
            return Some(Self::under(Path::new(&root)));
        }
        let data = dirs::data_dir()?.join(APP_ID);
        let logs = if cfg!(target_os = "macos") {
            dirs::home_dir()?.join("Library/Logs").join(APP_ID)
        } else {
            data.join("logs")
        };
        Some(Self {
            config: dirs::config_dir()?.join(APP_ID),
            data,
            logs,
            installed: true,
        })
    }

    pub fn settings_file(&self) -> PathBuf {
        self.config.join("settings.json")
    }

    pub fn ui_state_file(&self) -> PathBuf {
        self.config.join("ui-state.json")
    }

    pub fn profile_file(&self) -> PathBuf {
        self.config.join("redmine-profile.md")
    }

    pub fn database_file(&self) -> PathBuf {
        self.data.join("logtime.db")
    }

    /// Scratch folder of the AI agent runs.
    pub fn ai_workdir(&self) -> PathBuf {
        self.data.join("ai")
    }
}
