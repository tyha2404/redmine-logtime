//! What the app keeps on this machine: settings, secrets, window state and logs.

mod files;
pub mod log;
mod paths;
mod secrets;
mod settings;
mod ui_state;
mod vault;

pub use ui_state::{UiState, WindowState};

pub use paths::{APP_ID, Paths};
pub use secrets::{Credentials, GoogleAuth, Storage};
pub use settings::{Problem, SaveError, SettingsFile};
pub use vault::{MemoryVault, Vault, VaultError};
