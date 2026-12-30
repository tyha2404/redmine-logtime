//! Everything the interface asks for. Calls may take seconds: never make them from the UI thread.

mod ai;
mod calendar;
pub mod chat_text;
pub mod draft;
mod gchat;
mod issues;
mod leave;
pub mod message;
mod report;
pub mod settings;
mod system;
pub mod update;
pub mod words;
mod write;

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub use ai::ToolStatus;
pub use ai_bridge::Progress;
pub use ai_bridge::profile::{ParentRule, Profile};
pub use ai_bridge::report::ReportTask;
pub use gchat::{GchatStatus, MAX_RANGE_DAYS};
pub use google_chat::{Endpoints as GoogleEndpoints, Message as ChatMessage, Space as ChatSpace};
pub use leave::{LeaveParent, LeaveSetup};
pub use logtime_config::Storage;
use logtime_config::{Credentials, Paths, SettingsFile};
use logtime_engine::Store;
pub use logtime_engine::fields::{FieldChoice, FieldOption, FieldRequest, SubtaskFields};
pub use logtime_engine::model;
pub use logtime_engine::plan::ApiCall;
pub use message::Failure;
use redmine_client::{ClientOptions, RedmineClient};
pub use report::{IssueBrief, LastReport, Learned, ReportView, TaskView};
pub use system::{HIDDEN, Opener};

/// The app's data and the calls on it. One per running app, shared by every page.
pub struct Service {
    paths: Paths,
    settings: SettingsFile,
    store: Result<Store, Failure>,
    credentials: Credentials,
    /// The PATH agents are looked for in; None asks the login shell.
    agent_path: Option<String>,
    agent_timeout: Duration,
    ai_running: AtomicBool,
    ai_cancel: AtomicBool,
    writing: AtomicBool,
    /// Where Google is; tests point it at a fake server.
    google: GoogleEndpoints,
    /// The Google access token and when it runs out. Never written to disk.
    google_token: Mutex<Option<(String, Instant)>>,
    signing_in: AtomicBool,
    sign_in_cancel: Arc<AtomicBool>,
    /// The parents last logged on, with the Redmine they belong to and when they were read.
    recent_parents: Mutex<Option<(String, Instant, Vec<IssueBrief>)>>,
    opener: Arc<Opener>,
    updates: update::Source,
}

impl Service {
    /// The data of the installed app, with the secrets in the OS keychain.
    pub fn open(paths: Paths) -> Result<Self, Failure> {
        let credentials = Credentials::for_paths(&paths);
        Self::with_credentials(paths, credentials)
    }

    /// Damaged settings or history do not stop the app: they are reported and left as they are.
    pub fn with_credentials(paths: Paths, credentials: Credentials) -> Result<Self, Failure> {
        let io = |e: std::io::Error| {
            Failure::logged(
                "data_folder",
                "Không mở được thư mục dữ liệu của app. Kiểm tra quyền rồi mở lại.",
                e,
            )
        };
        let settings = SettingsFile::open(&paths).map_err(io)?;
        std::fs::create_dir_all(&paths.data).map_err(io)?;
        let store = Store::open(&paths.database_file()).map_err(|e| match e {
            logtime_engine::Error::Newer => Failure::new("newer", e.to_string()),
            e => Failure::logged(
                "history_damaged",
                "Không đọc được lịch sử ghi. File được giữ nguyên, chưa ghi được cho tới khi sửa.",
                e,
            ),
        });
        Ok(Self {
            paths,
            settings,
            store,
            credentials,
            agent_path: None,
            agent_timeout: Duration::from_secs(15 * 60),
            ai_running: AtomicBool::new(false),
            ai_cancel: AtomicBool::new(false),
            writing: AtomicBool::new(false),
            google: GoogleEndpoints::default(),
            google_token: Mutex::new(None),
            signing_in: AtomicBool::new(false),
            sign_in_cancel: Arc::default(),
            recent_parents: Mutex::new(None),
            opener: Arc::new(system::open_with_system),
            updates: update::Source::released(),
        })
    }

    /// Looks for the agents on `path` only, so tests can stand in their own.
    pub fn with_agent_path(mut self, path: impl Into<String>) -> Self {
        self.agent_path = Some(path.into());
        self
    }

    /// Stops an agent after `timeout` instead of the usual quarter of an hour.
    pub fn with_agent_timeout(mut self, timeout: Duration) -> Self {
        self.agent_timeout = timeout;
        self
    }

    /// Talks to `endpoints` instead of Google, so tests can stand in their own.
    pub fn with_google(mut self, endpoints: GoogleEndpoints) -> Self {
        self.google = endpoints;
        self
    }

    /// Opens pages and folders with `opener`, so tests open nothing on the screen.
    pub fn with_opener(
        mut self,
        opener: impl Fn(&str) -> std::io::Result<()> + Send + Sync + 'static,
    ) -> Self {
        self.opener = Arc::new(opener);
        self
    }

    /// Looks for new versions in `source`, so tests ask no one and replace nothing.
    pub fn with_updates(mut self, source: update::Source) -> Self {
        self.updates = source;
        self
    }

    pub fn paths(&self) -> &Paths {
        &self.paths
    }

    pub fn store(&self) -> Result<&Store, Failure> {
        self.store.as_ref().map_err(Clone::clone)
    }

    /// A client for the saved Redmine, or for `url` and `key` when given.
    fn client(
        &self,
        url: Option<&str>,
        key: Option<&str>,
        accept_invalid_certs: bool,
    ) -> Result<RedmineClient, Failure> {
        let saved = self.settings.settings();
        let url = url.map_or(saved.redmine_url, str::to_string);
        if url.trim().is_empty() {
            return Err(Failure::new(
                "not_configured",
                "Chưa có địa chỉ Redmine. Vào Cài đặt để nhập.",
            ));
        }
        let key = match key.filter(|k| !k.trim().is_empty()) {
            Some(key) => key.to_string(),
            None => self.api_key()?.ok_or_else(|| {
                Failure::new("not_configured", "Chưa có API key. Vào Cài đặt để nhập.")
            })?,
        };
        Ok(RedmineClient::new(
            &url,
            &key,
            ClientOptions {
                accept_invalid_certs,
            },
        )?)
    }
}
