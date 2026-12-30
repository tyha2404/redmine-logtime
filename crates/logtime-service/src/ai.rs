//! Runs the chosen CLI agent: one job at a time, cancellable, with its progress lines.

use std::process::Command;
use std::sync::OnceLock;
use std::sync::atomic::Ordering;

use ai_bridge::{AgentRunner, AiAgent, Progress, RedmineMcp};
use logtime_core::Settings;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::{Failure, Service};

/// Apps started from the Finder or the dock miss the shell's PATH: ask the login shell once.
pub(crate) fn login_path() -> &'static str {
    static PATH: OnceLock<String> = OnceLock::new();
    PATH.get_or_init(|| {
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into());
        Command::new(shell)
            .args(["-ilc", "printf '__PATH__%s' \"$PATH\""])
            .output()
            .ok()
            .and_then(|o| {
                let out = String::from_utf8_lossy(&o.stdout).into_owned();
                out.rsplit_once("__PATH__")
                    .map(|(_, p)| p.trim().to_string())
            })
            .filter(|p| !p.is_empty())
            .unwrap_or_else(|| std::env::var("PATH").unwrap_or_default())
    })
}

/// The first line `program --version` prints, or None when it does not run.
fn version_of(program: &str, path: &str) -> Option<String> {
    let mut command = Command::new(program);
    let out = command.arg("--version").env("PATH", path).output().ok()?;
    let said = String::from_utf8_lossy(&out.stdout);
    let line = said.lines().next().unwrap_or_default().trim().to_string();
    out.status.success().then_some(line)
}

/// Claude rejected its credentials (e.g. a stale ANTHROPIC_API_KEY).
fn is_auth_error(msg: &str) -> bool {
    let m = msg.to_lowercase();
    [
        "api key",
        "authentication",
        "unauthorized",
        "401",
        "oauth",
        "đăng nhập",
    ]
    .iter()
    .any(|k| m.contains(k))
}

/// What went wrong with an agent and what to do about it. Its raw output only goes to the log.
fn agent_failure(error: ai_bridge::Error) -> Failure {
    use ai_bridge::Error as Agent;
    match &error {
        Agent::NotInstalled { .. } => Failure::new("agent_missing", error.to_string()),
        Agent::Cancelled => Failure::new("cancelled", error.to_string()),
        Agent::Agent { name, msg } if is_auth_error(msg) => {
            let message = format!(
                "{name} chưa đăng nhập được. Mở {name} trong Terminal, đăng nhập (Claude dùng /login) rồi thử lại."
            );
            Failure::logged("agent_login", &message, &error)
        }
        // The agent's own words, e.g. a quota that ran out.
        Agent::Agent { name, msg } => {
            let said: String = msg
                .lines()
                .next()
                .unwrap_or_default()
                .chars()
                .take(200)
                .collect();
            let message = format!("{name} báo lỗi: {said}. Xử lý xong thì thử lại.");
            Failure::logged("agent", &message, &error)
        }
        Agent::Timeout { name, .. } => {
            let message =
                format!("{name} chạy quá lâu nên đã bị dừng. Chia nhỏ báo cáo hoặc thử lại sau.");
            Failure::logged("agent_timeout", &message, &error)
        }
        // The answer can quote the report: only say that it was unusable.
        Agent::BadOutput { name, .. } => {
            let message = format!(
                "{name} trả kết quả không dùng được. Thử lại, hoặc đổi agent trong Cài đặt."
            );
            Failure::logged("agent", &message, "unusable answer")
        }
        Agent::Failed { name, .. } => {
            let message = format!(
                "{name} dừng giữa chừng. Thử lại; nếu vẫn lỗi, bấm Chạy thử trong Cài đặt."
            );
            Failure::logged("agent", &message, &error)
        }
        Agent::Io(_) => Failure::logged(
            "agent",
            "Không chạy được agent AI trên máy này. Thử lại, hoặc đổi agent trong Cài đặt.",
            &error,
        ),
    }
}

/// A program the AI needs, and whether this machine has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolStatus {
    pub name: &'static str,
    /// None when it is not installed.
    pub version: Option<String>,
    pub install_hint: &'static str,
}

impl Service {
    /// Asks the chosen agent for one sentence, to see that it runs and is signed in.
    pub async fn ai_test(&self) -> Result<String, Failure> {
        #[derive(Deserialize)]
        struct Pong {
            reply: String,
        }
        let _job = self.begin_ai()?;
        let schema = json!({"type": "object", "required": ["reply"],
            "properties": {"reply": {"type": "string"}}});
        let prompt = "Trả lời đúng một câu ngắn bằng tiếng Việt: \"Sẵn sàng phân tích báo cáo.\"";
        let pong: Pong = self.run_agent(prompt, &schema, None, &mut |_| {}).await?;
        Ok(pong.reply)
    }

    /// The agents and `uvx`, which runs the Redmine server they read from.
    pub async fn tools(&self) -> Vec<ToolStatus> {
        let mut wanted: Vec<_> = AiAgent::ALL
            .iter()
            .map(|agent| ai_bridge::agents::info(*agent))
            .map(|info| (info.program, info.install_hint))
            .collect();
        wanted.push(("uvx", "curl -LsSf https://astral.sh/uv/install.sh | sh"));
        // Each `--version` is its own process: ask them all at once.
        let asked = wanted.into_iter().map(|(name, install_hint)| {
            let path = self.agent_path.clone();
            tokio::task::spawn_blocking(move || {
                let path = path.unwrap_or_else(|| login_path().to_string());
                ToolStatus {
                    name,
                    version: version_of(name, &path),
                    install_hint,
                }
            })
        });
        let mut tools = Vec::new();
        for answer in asked.collect::<Vec<_>>() {
            tools.extend(answer.await.ok());
        }
        tools
    }

    /// Asks the running job to stop.
    pub fn cancel_ai(&self) {
        self.ai_cancel.store(true, Ordering::Release);
    }

    pub fn ai_running(&self) -> bool {
        self.ai_running.load(Ordering::Acquire)
    }

    fn runner(&self, settings: &Settings, ignore_user_settings: bool) -> AgentRunner {
        AgentRunner {
            agent: settings.ai_agent,
            model: Some(settings.ai_model.clone()),
            program: None,
            home: None,
            path_env: self
                .agent_path
                .clone()
                .unwrap_or_else(|| login_path().to_string()),
            workdir: self.paths.data.join("ai"),
            timeout: self.agent_timeout,
            ignore_user_settings,
        }
    }

    pub(crate) fn redmine_mcp(&self, settings: &Settings) -> Result<RedmineMcp, Failure> {
        let api_key = self.api_key()?.ok_or_else(|| {
            Failure::new("not_configured", "Chưa có API key. Vào Cài đặt để nhập.")
        })?;
        Ok(RedmineMcp {
            url: settings.redmine_url.clone(),
            api_key,
            accept_invalid_certs: settings.accept_invalid_certs,
            instructions: Some(self.paths.config.join("redmine-profile.md")),
        })
    }

    /// Runs the agent. When the user's Claude config carries an API key that fails headless,
    /// retries once with the claude.ai login and remembers that choice.
    pub(crate) async fn run_agent<T: DeserializeOwned>(
        &self,
        prompt: &str,
        schema: &Value,
        mcp: Option<&RedmineMcp>,
        on_progress: &mut (dyn FnMut(Progress) + Send),
    ) -> Result<T, Failure> {
        let settings = self.settings();
        let ignore = settings.claude_ignore_user_settings;
        let first = self
            .runner(&settings, ignore)
            .run(prompt, schema, mcp, &self.ai_cancel, on_progress)
            .await;
        match first {
            Err(ai_bridge::Error::Agent { msg, .. })
                if settings.ai_agent == AiAgent::Claude && !ignore && is_auth_error(&msg) =>
            {
                let out = self
                    .runner(&settings, true)
                    .run(prompt, schema, mcp, &self.ai_cancel, on_progress)
                    .await
                    .map_err(|e| match &e {
                        ai_bridge::Error::Agent { msg, .. } if is_auth_error(msg) => {
                            let message = "Claude từ chối cả API key trong cấu hình lẫn tài khoản claude.ai. Chạy `claude` trong Terminal, đăng nhập bằng /login rồi thử lại.";
                            Failure::logged("agent_login", message, &e)
                        }
                        _ => agent_failure(e),
                    })?;
                let mut settings = self.settings();
                settings.claude_ignore_user_settings = true;
                self.store_settings(settings)?;
                Ok(out)
            }
            other => other.map_err(agent_failure),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_auth_failures() {
        assert!(is_auth_error("Invalid API key · Fix external API key"));
        assert!(is_auth_error("OAuth token has expired"));
        assert!(is_auth_error("chưa đăng nhập. Chạy agy trong Terminal"));
        assert!(!is_auth_error("Không đọc được task cha #12"));
    }
}
