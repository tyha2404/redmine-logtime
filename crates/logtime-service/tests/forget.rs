//! Forgetting is about this machine: Redmine hears nothing of it.

use logtime_config::{Credentials, MemoryVault, Paths};
use logtime_core::Settings;
use logtime_service::{Learned, Service};
use wiremock::MockServer;

#[tokio::test]
async fn forgetting_is_local() {
    let server = MockServer::start().await;
    let dir = tempfile::tempdir().unwrap();
    let vault = MemoryVault::default();
    let open = || {
        let credentials = Credentials::with_vault(vault.clone());
        Service::with_credentials(Paths::under(dir.path()), credentials).unwrap()
    };
    let service = open();
    let settings = Settings {
        redmine_url: server.uri(),
        ..Settings::default()
    };
    service.save_settings(settings).unwrap();
    service.save_api_key("0123456789abcdef").unwrap();
    let learned = Learned {
        text: "Sửa công nợ".into(),
        parent_id: 42,
        parent_subject: "Quản lý công nợ".into(),
        subtask_id: None,
        subtask_subject: "Sửa công nợ".into(),
        project_hint: String::new(),
        comment: String::new(),
    };
    assert_eq!(service.remember_tasks(vec![learned]).unwrap(), 1);
    assert!(service.is_configured());

    service.forget_memory().unwrap();
    assert_eq!(service.memory_count().unwrap(), 0);
    assert!(service.has_api_key(), "only the memory goes");
    service.remove_api_key().unwrap();
    assert!(!service.is_configured());

    let again = open();
    assert_eq!(again.memory_count().unwrap(), 0);
    assert!(!again.has_api_key());
    assert_eq!(again.settings().redmine_url, server.uri());
    assert!(server.received_requests().await.unwrap().is_empty());
}
