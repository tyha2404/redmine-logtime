//! The agents, stood in for by shell scripts.
#![cfg(unix)]

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use logtime_config::{Credentials, MemoryVault, Paths};
use logtime_core::{AiAgent, Settings};
use logtime_service::Service;

const KEY: &str = "0123456789abcdef0123456789abcdef01234567";

fn service(dir: &Path) -> Service {
    let credentials = Credentials::with_vault(MemoryVault::default());
    credentials.set_api_key(KEY).unwrap();
    let service = Service::with_credentials(Paths::under(dir), credentials).unwrap();
    service
        .save_settings(Settings {
            // Nothing listens there: only the agent is under test.
            redmine_url: "http://127.0.0.1:9".into(),
            ..Settings::default()
        })
        .unwrap();
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    service.with_agent_path(format!("{}:/bin:/usr/bin", dir.join("bin").display()))
}

/// Writes a program from another process: were it written here, a process started meanwhile by
/// another test would hold it open, and running it would fail with "text file busy".
fn program(file: &std::path::Path, script: &str) {
    let source = file.with_extension("source");
    std::fs::write(&source, script).expect("script");
    let copied = std::process::Command::new("/bin/sh")
        .args(["-c", "cp \"$1\" \"$2\" && chmod 755 \"$2\"", "sh"])
        .args([source.as_path(), file])
        .status();
    assert!(copied.expect("sh").success());
}

fn claude(dir: &Path, script: &str) {
    program(&dir.join("bin/claude"), &format!("#!/bin/sh\n{script}\n"));
}

#[tokio::test]
async fn a_failed_agent_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let service = service(dir.path()).with_agent_timeout(Duration::from_secs(1));
    let report = || "Sửa feedback công nợ".to_string();

    let missing = service.analyze_report(report(), None, &mut |_| {}).await;
    let missing = missing.unwrap_err();
    assert_eq!(missing.kind, "agent_missing");
    assert!(missing.message.contains("Cài"), "{missing:?}");

    claude(
        dir.path(),
        r#"cat > /dev/null; echo '{"type":"result","is_error":true,"result":"Please run /login · Invalid API key"}'"#,
    );
    let signed_out = service.analyze_report(report(), None, &mut |_| {}).await;
    let signed_out = signed_out.unwrap_err();
    assert_eq!(signed_out.kind, "agent_login");
    assert!(signed_out.message.contains("/login"), "{signed_out:?}");

    claude(
        dir.path(),
        "cat > /dev/null; echo 'boom in /Users/dev/x.js' >&2; exit 3",
    );
    let broken = service.analyze_report(report(), None, &mut |_| {}).await;
    let broken = broken.unwrap_err();
    assert_eq!(broken.kind, "agent");
    assert!(broken.message.contains("hử lại"), "{broken:?}");
    assert!(!broken.message.contains("/Users"), "{broken:?}");

    claude(dir.path(), "cat > /dev/null; exec sleep 20");
    let slow = service.analyze_report(report(), None, &mut |_| {}).await;
    let slow = slow.unwrap_err();
    assert_eq!(slow.kind, "agent_timeout");
    assert!(slow.message.contains("hử lại"), "{slow:?}");
    assert!(!service.ai_running(), "the slot is free again");

    let service = Arc::new(service.with_agent_timeout(Duration::from_secs(20)));
    let running = tokio::spawn({
        let service = service.clone();
        async move { service.analyze_report(report(), None, &mut |_| {}).await }
    });
    while !service.ai_running() {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    tokio::time::sleep(Duration::from_millis(100)).await;
    service.cancel_ai();
    assert_eq!(running.await.unwrap().unwrap_err().kind, "cancelled");

    let last = service.last_report(None).unwrap();
    assert_eq!(last.text, report(), "what was typed is kept");
    assert!(last.view.is_none());
    assert!(service.batches(50).unwrap().is_empty());
}

/// An answer of `claude`, which also keeps the prompt it was given in `prompt`.
fn answers(dir: &Path, value: serde_json::Value) {
    let line = serde_json::json!({"type": "result", "is_error": false, "result": "", "structured_output": value});
    let prompt = dir.join("prompt");
    claude(
        dir,
        &format!("cat > '{}'\ncat <<'END'\n{line}\nEND", prompt.display()),
    );
}

#[tokio::test]
async fn the_profile_reaches_the_prompt() {
    let dir = tempfile::tempdir().unwrap();
    let service = service(dir.path()).with_agent_timeout(Duration::from_secs(20));

    let tools = service.tools().await;
    let names: Vec<_> = tools.iter().map(|t| t.name).collect();
    assert_eq!(names, ["claude", "agy", "opencode", "uvx"]);
    let missing =
        |t: &logtime_service::ToolStatus| t.version.is_none() && !t.install_hint.is_empty();
    assert!(tools.iter().all(missing), "{tools:?}");
    claude(dir.path(), "echo '9.9.1 (Claude Code)'; echo more");
    let tools = service.tools().await;
    assert_eq!(tools[0].version.as_deref(), Some("9.9.1 (Claude Code)"));

    // Every agent is asked under its own name.
    for (agent, name) in [
        (AiAgent::Agy, "Antigravity"),
        (AiAgent::Opencode, "opencode"),
    ] {
        let mut settings = service.settings();
        settings.ai_agent = agent;
        service.save_settings(settings).unwrap();
        let missing = service.ai_test().await.unwrap_err();
        assert_eq!(missing.kind, "agent_missing");
        assert!(missing.message.contains(name), "{missing:?}");
    }
    let mut settings = service.settings();
    settings.ai_agent = AiAgent::Claude;
    service.save_settings(settings).unwrap();
    answers(dir.path(), serde_json::json!({"reply": "Sẵn sàng."}));
    assert_eq!(service.ai_test().await.unwrap(), "Sẵn sàng.");
    assert!(!service.ai_running());

    // Notes come first, what the agent finds later does not replace them.
    service.save_notes("Task cha là tracker Feature").unwrap();
    let found = serde_json::json!({
        "parent_rule": {"tracker_ids": [4], "tracker_names": ["Epic"], "author_ids": [], "author_names": [],
                        "role_names": ["BA"], "description": "Epic do BA tạo"},
        "subtask_tracker_id": 2, "leave_issue_id": null, "projects": [], "naming": "", "summary": "Có hai cấp",
        "user_notes": "", "generated_at": null,
    });
    answers(dir.path(), found);
    let profile = service.discover_profile(&mut |_| {}).await.unwrap();
    assert_eq!(profile.user_notes, "Task cha là tracker Feature");
    assert!(profile.generated_at.is_some());
    let notes = service.save_notes("Task cha là tracker Epic").unwrap();
    assert_eq!(notes.parent_rule.description, "Epic do BA tạo");
    assert_eq!(service.profile().unwrap().unwrap(), notes);

    // Both the prompt and the instructions of the Redmine server tell the agent.
    let _ = service
        .analyze_report("Sửa công nợ".into(), None, &mut |_| {})
        .await;
    let prompt = std::fs::read_to_string(dir.path().join("prompt")).unwrap();
    let instructions = std::fs::read_to_string(service.paths().profile_file()).unwrap();
    for text in [prompt, instructions] {
        assert!(text.contains("Epic do BA tạo"), "{text}");
        assert!(text.contains("Task cha là tracker Epic"), "{text}");
    }
}

#[tokio::test]
async fn a_rejected_key_falls_back_to_the_login() {
    let dir = tempfile::tempdir().unwrap();
    let service = service(dir.path()).with_agent_timeout(Duration::from_secs(20));
    // The key of the user's own Claude settings is refused; the claude.ai login works.
    let refused =
        r#"{"type":"result","is_error":true,"result":"Invalid API key · Fix external API key"}"#;
    let ready = r#"{"type":"result","is_error":false,"result":"","structured_output":{"reply":"Sẵn sàng."}}"#;
    let script = format!(
        "cat > /dev/null\necho x >> '{}'\ncase \"$*\" in *--setting-sources*) echo '{ready}';; *) echo '{refused}';; esac",
        dir.path().join("runs").display()
    );
    claude(dir.path(), &script);
    let runs = || {
        std::fs::read_to_string(dir.path().join("runs"))
            .unwrap()
            .lines()
            .count()
    };

    assert!(!service.settings().claude_ignore_user_settings);
    assert_eq!(service.ai_test().await.unwrap(), "Sẵn sàng.");
    assert_eq!(runs(), 2);
    assert!(service.settings().claude_ignore_user_settings, "remembered");
    service.ai_test().await.unwrap();
    assert_eq!(runs(), 3, "the refused key is not tried again");

    // Neither works: say how to sign in, and remember nothing.
    let mut settings = service.settings();
    settings.claude_ignore_user_settings = false;
    service.save_settings(settings).unwrap();
    claude(dir.path(), &format!("cat > /dev/null; echo '{refused}'"));
    let signed_out = service.ai_test().await.unwrap_err();
    assert_eq!(signed_out.kind, "agent_login");
    assert!(signed_out.message.contains("/login"), "{signed_out:?}");
    assert!(!service.settings().claude_ignore_user_settings);
}
