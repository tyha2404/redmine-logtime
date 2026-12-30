//! `settings.json`, written by the old app and this one.

use std::path::PathBuf;
use std::sync::Mutex;

use logtime_core::Settings;
use serde_json::Value;

use crate::{Paths, files};

/// Version of the layout of `settings.json`; a file without one is version 1.
const SCHEMA: u64 = 1;

/// Why the file on disk is left alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    Damaged,
    Newer,
}

#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    #[error("settings.json is damaged or from a newer version; it is left as it is")]
    Locked(Problem),
    #[error("cannot write settings.json: {0}")]
    Io(#[from] std::io::Error),
}

pub struct SettingsFile {
    path: PathBuf,
    problem: Option<Problem>,
    current: Mutex<Settings>,
}

impl SettingsFile {
    /// Reads the file. A missing one gives the defaults; a damaged or newer one gives the defaults too,
    /// and [`Self::problem`] says why it will not be written.
    pub fn open(paths: &Paths) -> std::io::Result<Self> {
        files::private_dir(&paths.config)?;
        let path = paths.settings_file();
        let (current, problem) = match std::fs::read(&path) {
            Ok(raw) => match parse(&raw) {
                Ok(settings) => (settings, None),
                Err(problem) => (Settings::default(), Some(problem)),
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (Settings::default(), None),
            Err(e) => return Err(e),
        };
        Ok(Self {
            path,
            problem,
            current: Mutex::new(current),
        })
    }

    pub fn settings(&self) -> Settings {
        self.current
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn problem(&self) -> Option<Problem> {
        self.problem
    }

    pub fn save(&self, settings: Settings) -> Result<(), SaveError> {
        if let Some(problem) = self.problem {
            return Err(SaveError::Locked(problem));
        }
        // Held across the write, so two saves never interleave.
        let mut current = self.current.lock().unwrap_or_else(|e| e.into_inner());
        let mut json = serde_json::to_value(&settings).map_err(std::io::Error::other)?;
        json["schema"] = SCHEMA.into();
        let raw = serde_json::to_vec_pretty(&json).map_err(std::io::Error::other)?;
        files::replace(&self.path, &raw)?;
        *current = settings;
        Ok(())
    }
}

fn parse(raw: &[u8]) -> Result<Settings, Problem> {
    let json: Value = serde_json::from_slice(raw).map_err(|_| Problem::Damaged)?;
    if json.get("schema").and_then(Value::as_u64).unwrap_or(1) > SCHEMA {
        return Err(Problem::Newer);
    }
    serde_json::from_value(json).map_err(|_| Problem::Damaged)
}
