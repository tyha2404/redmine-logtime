//! Google Chat with a fake Google on 127.0.0.1.

use std::io::{Read as _, Write as _};
use std::sync::Mutex;

use chrono::NaiveDate;
use logtime_config::{Credentials, GoogleAuth, MemoryVault, Paths};
use logtime_service::{GoogleEndpoints, Service};
use serde_json::json;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn auth() -> GoogleAuth {
    GoogleAuth {
        client_id: "123.apps.googleusercontent.com".into(),
        client_secret: "secret".into(),
        refresh_token: "refresh".into(),
        user_id: "42".into(),
        email: "dev@congty.vn".into(),
    }
}

struct Google {
    server: MockServer,
    dir: tempfile::TempDir,
    vault: MemoryVault,
}

impl Google {
    async fn start() -> Self {
        let google = Self {
            server: MockServer::start().await,
            dir: tempfile::tempdir().unwrap(),
            vault: MemoryVault::default(),
        };
        // {"sub":"42","email":"dev@congty.vn"} between two parts nobody reads.
        let id_token = "e30.eyJzdWIiOiI0MiIsImVtYWlsIjoiZGV2QGNvbmd0eS52biJ9.x";
        let tokens = json!({"access_token": "at", "expires_in": 3600, "refresh_token": "refresh",
                            "id_token": id_token});
        google.answer("POST", "/token", tokens).await;
        google.answer("POST", "/revoke", json!({})).await;
        google
    }

    async fn answer(&self, verb: &str, route: &str, body: serde_json::Value) {
        Mock::given(method(verb))
            .and(path(route))
            .respond_with(ResponseTemplate::new(200).set_body_json(body))
            .mount(&self.server)
            .await;
    }

    fn credentials(&self) -> Credentials {
        Credentials::with_vault(self.vault.clone())
    }

    fn service(&self) -> Service {
        let url = self.server.uri();
        Service::with_credentials(Paths::under(self.dir.path()), self.credentials())
            .unwrap()
            .with_google(GoogleEndpoints {
                auth: format!("{url}/auth"),
                token: format!("{url}/token"),
                revoke: format!("{url}/revoke"),
                chat: url,
            })
    }
}

fn d(day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 10, day).unwrap()
}

#[tokio::test]
async fn messages_are_read_only() {
    let google = Google::start().await;
    let service = google.service();
    assert!(!service.gchat_status().connected);
    let refused = service.gchat_spaces().await.unwrap_err();
    assert_eq!(refused.kind, "not_connected");
    assert!(refused.message.contains("Cài đặt"), "{refused:?}");

    google.credentials().set_google(Some(auth())).unwrap();
    let status = service.gchat_status();
    assert_eq!(status.email.as_deref(), Some("dev@congty.vn"));

    let space = json!({"name": "spaces/TEAM", "displayName": "Team", "spaceType": "SPACE"});
    google
        .answer("GET", "/v1/spaces", json!({ "spaces": [space] }))
        .await;
    let message = |n: u32, sender: &str, text: &str| {
        json!({"name": format!("spaces/TEAM/messages/{n}"), "createTime": "2026-10-26T03:00:00Z",
               "sender": {"name": sender}, "text": text})
    };
    let messages = [
        message(1, "users/42", "Sửa feedback công nợ"),
        message(2, "users/7", "Việc của người khác"),
    ];
    google
        .answer(
            "GET",
            "/v1/spaces/TEAM/messages",
            json!({ "messages": messages }),
        )
        .await;

    let spaces = service.gchat_spaces().await.unwrap();
    assert_eq!(spaces[0].display_name, "Team");
    let mine = service
        .gchat_messages("spaces/TEAM", d(26), d(26))
        .await
        .unwrap();
    let texts: Vec<_> = mine.iter().map(|m| m.text.as_str()).collect();
    assert_eq!(texts, ["Sửa feedback công nợ"]);

    let backwards = service.gchat_messages("spaces/TEAM", d(27), d(26)).await;
    assert!(backwards.unwrap_err().message.contains("trước"));
    let long = service
        .gchat_messages(
            "spaces/TEAM",
            d(1),
            d(1).checked_add_days(chrono::Days::new(62)).unwrap(),
        )
        .await;
    assert!(long.unwrap_err().message.contains("62 ngày"));

    let calls = google.server.received_requests().await.unwrap();
    for call in calls {
        let to_chat = call.url.path().starts_with("/v1/");
        assert!(!to_chat || call.method.as_str() == "GET", "{}", call.url);
    }
}

/// What the browser does once the user agrees: it goes back to the app's address.
fn browser_agrees(auth_url: &str) {
    let (_, query) = auth_url.split_once('?').unwrap();
    let field = |name: &str| {
        let pair = query
            .split('&')
            .find_map(|p| p.split_once('=').filter(|(k, _)| *k == name));
        pair.unwrap().1.replace("%3A", ":").replace("%2F", "/")
    };
    let redirect = field("redirect_uri");
    let address = redirect.strip_prefix("http://").unwrap();
    let (host, _) = address.split_once('/').unwrap_or((address, ""));
    let (host, state) = (host.to_string(), field("state"));
    std::thread::spawn(move || {
        let mut stream = std::net::TcpStream::connect(&host).unwrap();
        let line = format!("GET /?code=c0de&state={state} HTTP/1.1\r\nHost: {host}\r\n\r\n");
        stream.write_all(line.as_bytes()).unwrap();
        let _ = stream.read(&mut [0; 512]);
    });
}

#[tokio::test]
async fn sign_in_asks_read_only() {
    let google = Google::start().await;
    let service = google.service();
    let id = "123.apps.googleusercontent.com";

    let blank = service.gchat_connect("", "", &|_| {}).await.unwrap_err();
    assert!(blank.message.contains("Client ID"));
    let odd = service
        .gchat_connect("abc", "s", &|_| {})
        .await
        .unwrap_err();
    assert!(odd.message.contains("apps.googleusercontent.com"));

    let opened = Mutex::new(String::new());
    let status = service
        .gchat_connect(id, "secret", &|url| {
            *opened.lock().unwrap() = url.to_string();
            browser_agrees(url);
        })
        .await
        .unwrap();
    assert!(status.connected);
    assert_eq!(status.email.as_deref(), Some("dev@congty.vn"));
    let url = opened.into_inner().unwrap();
    let scopes = url.split('&').find(|p| p.contains("scope=")).unwrap();
    assert_eq!(
        scopes.matches("chat.").count(),
        scopes.matches(".readonly").count(),
        "every Chat scope is read only: {scopes}"
    );

    // Waiting for the browser can be stopped, and the saved sign-in stays.
    let stop = |_: &str| service.gchat_cancel_connect();
    let waiting = service.gchat_connect(id, "secret", &stop).await;
    assert_eq!(waiting.unwrap_err().kind, "cancelled");
    assert!(service.gchat_status().connected);

    assert!(!service.gchat_disconnect().await.unwrap().connected);
    assert!(google.credentials().google().unwrap().is_none());
}

#[tokio::test]
async fn an_access_token_is_used_until_google_refuses_it() {
    let google = Google::start().await;
    google.credentials().set_google(Some(auth())).unwrap();
    let service = google.service();
    let spaces = || Mock::given(method("GET")).and(path("/v1/spaces"));
    let empty = ResponseTemplate::new(200).set_body_json(json!({"spaces": []}));
    spaces()
        .respond_with(empty.clone())
        .up_to_n_times(2)
        .mount(&google.server)
        .await;
    spaces()
        .respond_with(ResponseTemplate::new(401).set_body_json(json!({})))
        .up_to_n_times(1)
        .mount(&google.server)
        .await;
    spaces().respond_with(empty).mount(&google.server).await;
    let tokens = async || {
        let calls = google.server.received_requests().await.unwrap();
        calls.iter().filter(|c| c.url.path() == "/token").count()
    };

    service.gchat_spaces().await.unwrap();
    service.gchat_spaces().await.unwrap();
    assert_eq!(tokens().await, 1, "the second call uses the same token");
    service.gchat_spaces().await.unwrap();
    assert_eq!(tokens().await, 2, "refused once, then a new one works");
}
