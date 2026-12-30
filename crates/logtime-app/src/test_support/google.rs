//! A fake Google: signs in, and has one group with the messages it is given.

use chrono::{Local, NaiveDate, TimeZone as _, Utc};
use logtime_config::GoogleAuth;
use logtime_service::GoogleEndpoints;
use serde_json::{Value, json};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

pub struct Google(MockServer);

impl Google {
    /// `messages` of the user in group "Team báo cáo": the day sent (at 17:05) and the text.
    pub fn start(messages: &[(NaiveDate, &str)]) -> Self {
        let google = Self(crate::runtime::block_on(MockServer::builder().start()));
        // {"sub":"42","email":"dev@congty.vn"} between two parts nobody reads.
        let id_token = "e30.eyJzdWIiOiI0MiIsImVtYWlsIjoiZGV2QGNvbmd0eS52biJ9.x";
        let tokens = json!({"access_token": "at", "expires_in": 3600, "refresh_token": "refresh",
                            "id_token": id_token});
        google.answer("POST", "/token", tokens);
        google.answer("POST", "/revoke", json!({}));
        let space = |id: &str, name: &str| json!({"name": format!("spaces/{id}"), "displayName": name, "spaceType": "SPACE"});
        let spaces = [space("OTHER", "An toàn"), space("TEAM", "Team báo cáo")];
        google.answer("GET", "/v1/spaces", json!({ "spaces": spaces }));
        google.answer("GET", "/v1/spaces/OTHER/messages", json!({"messages": []}));
        let messages: Vec<Value> = messages
            .iter()
            .enumerate()
            .map(|(n, (day, text))| {
                let at = Local.from_local_datetime(&day.and_hms_opt(17, 5, 0).unwrap());
                json!({"name": format!("spaces/TEAM/messages/{n}"), "text": text,
                       "createTime": at.unwrap().with_timezone(&Utc).to_rfc3339(), "sender": {"name": "users/42"}})
            })
            .collect();
        google.answer(
            "GET",
            "/v1/spaces/TEAM/messages",
            json!({ "messages": messages }),
        );
        google
    }

    /// The messages of the first group come only after `delay`.
    pub fn slow_first_group(&self, delay: std::time::Duration) {
        let answer = ResponseTemplate::new(200).set_body_json(json!({"messages": []}));
        let mock = Mock::given(path("/v1/spaces/OTHER/messages"))
            .respond_with(answer.set_delay(delay))
            .with_priority(1);
        crate::runtime::block_on(mock.mount(&self.0));
    }

    fn answer(&self, verb: &str, route: &str, body: Value) {
        let mock = Mock::given(method(verb))
            .and(path(route))
            .respond_with(ResponseTemplate::new(200).set_body_json(body));
        crate::runtime::block_on(mock.mount(&self.0));
    }

    /// The time ranges messages were asked for, as sent to Google.
    pub fn asked(&self) -> Vec<String> {
        let calls = crate::runtime::block_on(self.0.received_requests()).unwrap();
        let asked = calls.iter().flat_map(|c| c.url.query_pairs().into_owned());
        asked
            .filter(|(k, _)| k == "filter")
            .map(|(_, v)| v)
            .collect()
    }

    pub(super) fn endpoints(&self) -> GoogleEndpoints {
        let url = self.0.uri();
        GoogleEndpoints {
            auth: format!("{url}/auth"),
            token: format!("{url}/token"),
            revoke: format!("{url}/revoke"),
            chat: url,
        }
    }

    pub(super) fn auth() -> GoogleAuth {
        GoogleAuth {
            client_id: "123.apps.googleusercontent.com".into(),
            client_secret: "secret".into(),
            refresh_token: "refresh".into(),
            user_id: "42".into(),
            email: "dev@congty.vn".into(),
        }
    }
}

/// What the browser does once the user agrees: it goes back to the app's address.
pub(super) fn agree(auth_url: &str) {
    use std::io::{Read as _, Write as _};
    let (_, query) = auth_url.split_once('?').expect("a sign-in page");
    let field = |name: &str| {
        let mut pairs = query.split('&').filter_map(|p| p.split_once('='));
        let (_, value) = pairs.find(|(k, _)| *k == name).expect("a field");
        value.replace("%3A", ":").replace("%2F", "/")
    };
    let (redirect, state) = (field("redirect_uri"), field("state"));
    let address = redirect.strip_prefix("http://").expect("this machine");
    let host = address.split('/').next().unwrap_or_default().to_string();
    std::thread::spawn(move || {
        let mut stream = std::net::TcpStream::connect(&host).expect("the app listens");
        let line = format!("GET /?code=abc&state={state} HTTP/1.1\r\nHost: {host}\r\n\r\n");
        stream.write_all(line.as_bytes()).expect("sent");
        let _ = stream.read(&mut [0; 512]);
    });
}
