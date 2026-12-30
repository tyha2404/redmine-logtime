//! A Redmine behind a certificate nobody signed.
#![cfg(unix)]

use std::process::{Child, Command, Stdio};

use logtime_config::{Credentials, MemoryVault, Paths};
use logtime_service::Service;

struct Server(Child);

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn free_port() -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap().port()
}

/// `openssl s_server` answering files of `dir`, whole HTTP answers included.
fn start(dir: &std::path::Path) -> (Server, u16) {
    let made = Command::new("openssl")
        .args([
            "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "2",
        ])
        .args([
            "-subj",
            "/CN=127.0.0.1",
            "-keyout",
            "key.pem",
            "-out",
            "cert.pem",
        ])
        .current_dir(dir)
        .output()
        .expect("openssl");
    assert!(made.status.success());
    let body = r#"{"user":{"id":5,"login":"dev1","firstname":"Dev","lastname":"A"}}"#;
    std::fs::create_dir_all(dir.join("users")).unwrap();
    let answer = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    std::fs::write(dir.join("users/current.json"), answer).unwrap();
    let port = free_port();
    let child = Command::new("openssl")
        .args(["s_server", "-quiet", "-HTTP", "-accept", &port.to_string()])
        .args(["-key", "key.pem", "-cert", "cert.pem"])
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("openssl s_server");
    let server = Server(child);
    for _ in 0..100 {
        if std::net::TcpStream::connect(("127.0.0.1", port)).is_ok() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    (server, port)
}

#[tokio::test]
async fn self_signed_needs_the_option() {
    let dir = tempfile::tempdir().unwrap();
    let (_server, port) = start(dir.path());
    let url = format!("https://127.0.0.1:{port}");
    let service = Service::with_credentials(
        Paths::under(&dir.path().join("app")),
        Credentials::with_vault(MemoryVault::default()),
    )
    .unwrap();
    let key = "0123456789abcdef0123456789abcdef01234567";

    let refused = service.connect(&url, key, false).await.unwrap_err();
    assert_eq!(refused.kind, "certificate", "{refused:?}");
    assert!(!service.is_configured());

    assert_eq!(
        service.connect(&url, key, true).await.unwrap().login,
        "dev1"
    );
    assert!(service.settings().accept_invalid_certs);
    // The choice is used by every later call, not only the first.
    assert_eq!(service.current_user().await.unwrap().login, "dev1");
}
