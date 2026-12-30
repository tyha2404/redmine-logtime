//! `ui-state.json`: conveniences of this machine. A damaged file is simply replaced.

use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};

use crate::{Paths, files};

static CHANGING: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WindowState {
    pub width: f32,
    pub height: f32,
    pub maximized: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiState {
    pub window: Option<WindowState>,
    /// The Google Chat group last imported from.
    pub gchat_space: Option<String>,
}

impl UiState {
    pub fn load(paths: &Paths) -> Self {
        std::fs::read(paths.ui_state_file())
            .ok()
            .and_then(|raw| serde_json::from_slice(&raw).ok())
            .unwrap_or_default()
    }

    /// Changes what is on disk, keeping what others change at the same time.
    pub fn update(paths: &Paths, change: impl FnOnce(&mut Self)) -> std::io::Result<()> {
        let _one_at_a_time = CHANGING.lock().unwrap_or_else(PoisonError::into_inner);
        let mut state = Self::load(paths);
        change(&mut state);
        state.save(paths)
    }

    pub fn save(&self, paths: &Paths) -> std::io::Result<()> {
        files::private_dir(&paths.config)?;
        let raw = serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?;
        files::replace(&paths.ui_state_file(), &raw)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_made_at_once_are_all_kept() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::under(dir.path());
        for round in 0..200 {
            let space = format!("spaces/{round}");
            let width = round as f32;
            std::thread::scope(|both| {
                both.spawn(|| UiState::update(&paths, |ui| ui.gchat_space = Some(space.clone())));
                both.spawn(|| {
                    UiState::update(&paths, |ui| {
                        ui.window = Some(WindowState {
                            width,
                            height: 600.0,
                            maximized: false,
                        })
                    })
                });
            });
            let now = UiState::load(&paths);
            assert_eq!(now.gchat_space, Some(space));
            assert_eq!(now.window.map(|w| w.width), Some(width));
        }
    }

    #[test]
    fn a_damaged_ui_state_is_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::under(dir.path());
        assert_eq!(UiState::load(&paths), UiState::default());

        let mine = UiState {
            window: Some(WindowState {
                width: 900.0,
                height: 600.0,
                maximized: false,
            }),
            gchat_space: Some("spaces/TEAM".into()),
        };
        mine.save(&paths).unwrap();
        assert_eq!(UiState::load(&paths), mine);

        std::fs::write(paths.ui_state_file(), "{broken").unwrap();
        assert_eq!(UiState::load(&paths), UiState::default());
        mine.save(&paths).unwrap();
        assert_eq!(UiState::load(&paths), mine);
    }
}
