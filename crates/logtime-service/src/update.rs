//! New versions of the app: which one is out, and putting it in the place of this one.
//!
//! A release is described by `latest.json` (scripts/ci/latest-json.sh). Its files are signed with
//! minisign; nothing that fails the check touches the installed app.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use logtime_core::version::is_newer;
use minisign_verify::{PublicKey, Signature};
use serde::Deserialize;

use crate::{Failure, Service};

const REPO: &str = "tyha2404/redmine-logtime";
/// The key the installed apps trust too (0.11: `tauri.conf.json`). Changing it locks them out.
const PUBLIC_KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEQyQUZDRDc4MkJEMDhCMEMKUldRTWk5QXJlTTJ2MHM5ckpqOWg5TDV0MGNmUU5lZHFqOTQyWFl1ZDlYUlJMalhjOU1BY2F0RnYK";

/// The one-line installer; running it again updates in place.
pub const INSTALL_COMMAND: &str = "curl -fsSL https://raw.githubusercontent.com/tyha2404/redmine-logtime/HEAD/scripts/install.sh | bash";

/// What a new version replaces.
#[derive(Debug, Clone)]
pub enum Target {
    /// The .app folder this app runs from.
    Bundle(PathBuf),
    /// A system package, installed by this command with the package's path added.
    Package {
        command: Vec<String>,
        /// This program, which the package replaces.
        program: PathBuf,
    },
}

/// Where new versions come from and where they go.
#[derive(Debug, Clone)]
pub struct Source {
    /// The signed release's `latest.json`.
    pub manifest: String,
    /// GitHub's answer about the latest release, for when there is no manifest.
    pub releases: String,
    pub public_key: String,
    /// This version.
    pub current: String,
    /// `<os>-<arch>-<bundle>`, as in the manifest.
    pub platform: String,
    /// None when this copy was not installed: it can only say what is out.
    pub target: Option<Target>,
}

/// A file of a release this app can install.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Download {
    pub url: String,
    pub signature: String,
}

/// A version newer than this one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    /// "Có gì mới".
    pub notes: Option<String>,
    /// None when this app cannot install it by itself.
    pub download: Option<Download>,
}

impl Source {
    /// The project's releases, for the copy of the app that is running.
    pub fn released() -> Self {
        let exe = std::env::current_exe().and_then(|exe| exe.canonicalize());
        let mac = cfg!(target_os = "macos");
        let (os, bundle) = if mac {
            ("darwin", "app")
        } else {
            ("linux", "deb")
        };
        Self {
            manifest: format!("https://github.com/{REPO}/releases/latest/download/latest.json"),
            releases: format!("https://api.github.com/repos/{REPO}/releases/latest"),
            public_key: PUBLIC_KEY.into(),
            current: env!("CARGO_PKG_VERSION").into(),
            platform: format!("{os}-{}-{bundle}", std::env::consts::ARCH),
            target: exe.ok().and_then(|exe| installed_at(&exe, mac)),
        }
    }
}

/// What replaces the app whose program is `exe`; None for a build that was never installed.
fn installed_at(exe: &Path, mac: bool) -> Option<Target> {
    if mac {
        // Redmine Logtime.app/Contents/MacOS/redmine-logtime
        let app = exe.ancestors().nth(3)?;
        let bundled = app.extension().is_some_and(|e| e == "app");
        bundled.then(|| Target::Bundle(app.into()))
    } else {
        let command = ["pkexec", "dpkg", "-i"].map(String::from).to_vec();
        exe.starts_with("/usr/bin").then(|| Target::Package {
            command,
            program: exe.into(),
        })
    }
}

#[derive(Deserialize)]
struct Manifest {
    version: String,
    #[serde(default)]
    notes: String,
    #[serde(default)]
    platforms: HashMap<String, Download>,
}

fn http() -> reqwest::Result<reqwest::Client> {
    reqwest::Client::builder()
        // GitHub answers no one without a name.
        .user_agent("redmine-logtime")
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(30))
        .build()
}

/// None when there is nothing at `url`.
async fn get(url: &str) -> reqwest::Result<Option<reqwest::Response>> {
    let answer = http()?.get(url).send().await?;
    if answer.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    answer.error_for_status().map(Some)
}

async fn read_manifest(url: &str) -> reqwest::Result<Option<Manifest>> {
    match get(url).await? {
        Some(answer) => answer.json().await.map(Some),
        None => Ok(None),
    }
}

/// The version of GitHub's latest release.
async fn latest_tag(url: &str) -> reqwest::Result<Option<String>> {
    #[derive(Deserialize)]
    struct Latest {
        tag_name: String,
    }
    let Some(answer) = get(url).await? else {
        return Ok(None);
    };
    let latest: Latest = answer.json().await?;
    Ok(Some(latest.tag_name.trim_start_matches('v').to_string()))
}

async fn download(url: &str, on_progress: &impl Fn(f32)) -> reqwest::Result<Vec<u8>> {
    let mut answer = http()?.get(url).send().await?.error_for_status()?;
    let total = answer.content_length().filter(|total| *total > 0);
    let mut bytes = Vec::new();
    while let Some(chunk) = answer.chunk().await? {
        bytes.extend_from_slice(&chunk);
        on_progress(total.map_or(0.0, |total| bytes.len() as f32 / total as f32));
    }
    Ok(bytes)
}

fn decoded(text: &str) -> Result<String, String> {
    let bytes = STANDARD.decode(text.trim()).map_err(|e| e.to_string())?;
    String::from_utf8(bytes).map_err(|e| e.to_string())
}

/// `bytes` were signed by the project, as a file of `version`. The manifest itself is not signed:
/// the file's name, which is, tells an older release put under a newer number.
fn verify(bytes: &[u8], signature: &str, key: &str, version: &str) -> Result<(), String> {
    let key = PublicKey::decode(&decoded(key)?).map_err(|e| e.to_string())?;
    let signature = Signature::decode(&decoded(signature)?).map_err(|e| e.to_string())?;
    key.verify(bytes, &signature, true)
        .map_err(|e| e.to_string())?;
    let comment = signature.trusted_comment();
    let file = comment.split('\t').find_map(|f| f.strip_prefix("file:"));
    let file = file.ok_or("the signature names no file")?;
    match file.contains(&format!("_{version}_")) {
        true => Ok(()),
        false => Err(format!("{file} is not version {version}")),
    }
}

/// Puts the app in the archive in the place of `app`. Everything is unpacked next to it first, so
/// that the exchange is two renames, and the old app comes back when the second one fails.
fn replace_bundle(app: &Path, archive: &[u8]) -> io::Result<()> {
    let missing = |what: &str| io::Error::new(io::ErrorKind::InvalidData, what.to_string());
    let folder = app.parent().ok_or_else(|| missing("no folder"))?;
    let name = app.file_name().ok_or_else(|| missing("no name"))?;
    let scratch = tempfile::Builder::new()
        .prefix(".redmine-logtime-")
        .tempdir_in(folder)?;
    let (new, old) = (scratch.path().join("new"), scratch.path().join("old"));
    tar::Archive::new(flate2::read::GzDecoder::new(archive)).unpack(&new)?;
    let unpacked = new.join("Redmine Logtime.app");
    if !unpacked.join("Contents/MacOS/redmine-logtime").is_file() {
        return Err(missing("the archive holds no app"));
    }
    std::fs::rename(app, &old)?;
    std::fs::rename(&unpacked, folder.join(name)).inspect_err(|_| {
        if let Err(e) = std::fs::rename(&old, app) {
            // Never delete the only copy left.
            tracing::error!("cannot put the old app back: {e}");
            let _ = scratch.keep();
        }
    })
}

fn install_package(command: &[String], name: &str, bytes: &[u8]) -> io::Result<()> {
    let scratch = tempfile::tempdir()?;
    let file = scratch.path().join(name);
    std::fs::write(&file, bytes)?;
    let (program, args) = command
        .split_first()
        .ok_or_else(|| io::Error::other("no installer"))?;
    let status = Command::new(program).args(args).arg(&file).status()?;
    match status.success() {
        true => Ok(()),
        false => Err(io::Error::other(format!("{program}: {status}"))),
    }
}

impl Service {
    /// The version that is out, when it is newer than this one.
    pub async fn new_version(&self) -> Result<Option<Release>, Failure> {
        let source = &self.updates;
        let release = match read_manifest(&source.manifest).await {
            Ok(Some(found)) => {
                let short = source.platform.rsplit_once('-').map(|(short, _)| short);
                let keys = [Some(source.platform.as_str()), short];
                let mut files = keys.into_iter().flatten();
                let file = files.find_map(|key| found.platforms.get(key)).cloned();
                Some(Release {
                    version: found.version,
                    notes: Some(found.notes).filter(|n| !n.trim().is_empty()),
                    download: file.filter(|_| source.target.is_some()),
                })
            }
            // A release without signed files, or no answer: the version is still worth knowing.
            other => {
                if let Err(e) = other {
                    tracing::warn!("cannot read the release manifest: {e}");
                }
                let tag = latest_tag(&source.releases).await.map_err(|e| {
                    let message = "Chưa kiểm tra được bản mới. Kiểm tra mạng rồi thử lại.";
                    Failure::logged("update_check", message, e)
                })?;
                tag.map(|version| Release {
                    version,
                    notes: None,
                    download: None,
                })
            }
        };
        Ok(release.filter(|r| is_newer(&r.version, &source.current)))
    }

    /// What to start again once a new version is in place.
    pub fn installed_app(&self) -> Option<&Path> {
        self.updates.target.as_ref().map(|target| match target {
            Target::Bundle(app) => app.as_path(),
            Target::Package { program, .. } => program.as_path(),
        })
    }

    /// Downloads `release`, checks its signature and puts it in the place of this app.
    /// `on_progress` gets the share downloaded, 0 to 1. Nothing else may write or analyse
    /// meanwhile: the app restarts right after.
    pub async fn install_version(
        &self,
        release: &Release,
        on_progress: impl Fn(f32) + Send + Sync,
    ) -> Result<(), Failure> {
        let _write = self.begin_write().map_err(|_| {
            Failure::new("busy", "Đang ghi lên Redmine. Đợi ghi xong rồi cập nhật.")
        })?;
        let _ai = self
            .begin_ai()
            .map_err(|_| Failure::new("busy", "AI đang phân tích. Đợi xong rồi cập nhật."))?;
        let (Some(file), Some(target)) = (&release.download, self.updates.target.clone()) else {
            let message = "App không tự cài được bản này. Dùng lệnh cài trong Cài đặt → Ứng dụng.";
            return Err(Failure::new("update_target", message));
        };
        let bytes = download(&file.url, &on_progress).await.map_err(|e| {
            let message =
                "Chưa tải được bản mới. Bản đang dùng vẫn nguyên. Kiểm tra mạng rồi thử lại.";
            Failure::logged("update_download", message, e)
        })?;
        let key = &self.updates.public_key;
        verify(&bytes, &file.signature, key, &release.version).map_err(|e| {
            let message = "File tải về bị hỏng hoặc không đúng chữ ký nên không cài. Bản đang dùng vẫn nguyên. Thử lại, hoặc dùng lệnh cài trong Cài đặt → Ứng dụng.";
            Failure::logged("update_signature", message, e)
        })?;
        let name = file.url.rsplit('/').next().unwrap_or("update").to_string();
        let install = move || match target {
            Target::Bundle(app) => replace_bundle(&app, &bytes),
            Target::Package { command, .. } => install_package(&command, &name, &bytes),
        };
        let done = tokio::task::spawn_blocking(install).await;
        let done = done.unwrap_or_else(|e| Err(io::Error::other(e)));
        done.map_err(|e| {
            let message = "Chưa cài được bản mới. Bản đang dùng vẫn nguyên. Thử lại, hoặc dùng lệnh cài trong Cài đặt → Ứng dụng.";
            Failure::logged("update_install", message, e)
        })?;
        tracing::info!("installed version {}", release.version);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_installed_copy_replaces_itself() {
        let app = "/Applications/Redmine Logtime.app";
        let exe = format!("{app}/Contents/MacOS/redmine-logtime");
        let found = installed_at(Path::new(&exe), true);
        assert!(matches!(found, Some(Target::Bundle(path)) if path == Path::new(app)));
        assert!(installed_at(Path::new("/code/target/debug/logtime-app"), true).is_none());

        let found = installed_at(Path::new("/usr/bin/redmine-logtime"), false);
        assert!(
            matches!(found, Some(Target::Package { command, .. }) if command == ["pkexec", "dpkg", "-i"])
        );
        assert!(installed_at(Path::new("/code/target/debug/logtime-app"), false).is_none());
    }

    #[test]
    fn the_released_key_can_be_read() {
        let key = decoded(PUBLIC_KEY).unwrap();
        assert!(PublicKey::decode(&key).is_ok());
    }
}
