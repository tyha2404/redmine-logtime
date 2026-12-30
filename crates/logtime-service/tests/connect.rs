//! Needs the Docker Redmine: scripts/redmine-test.sh
#![cfg(feature = "redmine-it")]

mod support;

use logtime_config::{Credentials, MemoryVault, Paths};
use logtime_service::Service;

#[tokio::test]
async fn connect_saves_the_key() {
    let dir = tempfile::tempdir().unwrap();
    let vault = MemoryVault::default();
    let service = Service::with_credentials(
        Paths::under(dir.path()),
        Credentials::with_vault(vault.clone()),
    )
    .unwrap();
    assert!(!service.is_configured());

    let wrong = service
        .connect(
            support::REDMINE_URL,
            "0000000000000000000000000000000000000000",
            false,
        )
        .await;
    assert_eq!(wrong.unwrap_err().kind, "unauthorized");
    assert!(!service.is_configured(), "a refused key saves nothing");

    let user = service
        .connect(support::REDMINE_URL, &support::api_key(), false)
        .await
        .unwrap();
    assert_eq!(user.login, "dev1");
    assert!(service.is_configured());
    assert_eq!(service.settings().redmine_url, support::REDMINE_URL);

    // A later start finds both.
    let again = Service::with_credentials(Paths::under(dir.path()), Credentials::with_vault(vault))
        .unwrap();
    assert!(again.is_configured());
    assert_eq!(again.current_user().await.unwrap().login, "dev1");
}
