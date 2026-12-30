//! What the app asks of the machine: open a page in the browser or a folder.

use std::process::{Command, Stdio};

use auto_launch::{AutoLaunchBuilder, MacOSLaunchMode};

use crate::{Failure, Service};

/// Hands an address or a folder to the system.
pub type Opener = dyn Fn(&str) -> std::io::Result<()> + Send + Sync;

pub(crate) fn open_with_system(target: &str) -> std::io::Result<()> {
    let program = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let mut child = Command::new(program)
        .arg(target)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    // Reaps it, however long the browser takes to start.
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// Started by the system at login: no window.
pub const HIDDEN: &str = "--hidden";

impl Service {
    /// Brings the system's login items in line with "Mở cùng máy". A copy that is not the
    /// installed app leaves them alone.
    pub fn apply_start_at_login(&self) -> Result<(), Failure> {
        if !self.paths.installed {
            return Ok(());
        }
        let wanted = self.settings().start_at_login;
        let apply = || -> Result<(), String> {
            let exe = std::env::current_exe().and_then(|exe| exe.canonicalize());
            let exe = exe.map_err(|e| e.to_string())?;
            let mut item = AutoLaunchBuilder::new();
            item.set_app_name("Redmine Logtime")
                .set_app_path(&exe.to_string_lossy())
                .set_macos_launch_mode(MacOSLaunchMode::LaunchAgent)
                .set_args(&[HIDDEN]);
            let item = item.build().map_err(|e| e.to_string())?;
            if item.is_enabled().is_ok_and(|enabled| enabled == wanted) {
                return Ok(());
            }
            let done = if wanted {
                item.enable()
            } else {
                item.disable()
            };
            done.map_err(|e| e.to_string())
        };
        apply().map_err(|e| {
            let message = "Đã lưu, nhưng chưa đổi được việc mở cùng máy. Thử lưu lại.";
            Failure::logged("autostart", message, e)
        })
    }

    /// Opens the sign-in page; the address holds no secret.
    pub fn open_browser(&self, url: &str) -> Result<(), Failure> {
        (self.opener)(url).map_err(|e| {
            let message = "Không mở được trình duyệt. Kiểm tra trình duyệt mặc định rồi thử lại.";
            Failure::logged("open", message, e)
        })
    }

    pub fn open_log_folder(&self) -> Result<(), Failure> {
        let failed = |e: std::io::Error| {
            let message = "Không mở được thư mục log. Thử lại sau.";
            Failure::logged("open", message, e)
        };
        std::fs::create_dir_all(&self.paths.logs).map_err(failed)?;
        (self.opener)(&self.paths.logs.to_string_lossy()).map_err(failed)
    }
}
