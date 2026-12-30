//! A fake Redmine on 127.0.0.1. It answers on the app's runtime, so it runs while the UI waits.

use std::time::Duration;

use chrono::NaiveDate;
use serde_json::{Value, json};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::day_of_month;

pub struct Redmine(pub(super) MockServer);

impl Redmine {
    /// A server of its own: `MockServer::start` hands over those of finished tests, whose last
    /// requests may still arrive.
    pub fn start() -> Self {
        Self(crate::runtime::block_on(MockServer::builder().start()))
    }

    pub fn url(&self) -> String {
        self.0.uri()
    }

    pub fn answer(&self, route: &str, status: u16, body: Value) {
        self.answer_after(route, status, body, Duration::ZERO);
    }

    pub fn answer_after(&self, route: &str, status: u16, body: Value, delay: Duration) {
        let response = ResponseTemplate::new(status)
            .set_body_json(body)
            .set_delay(delay);
        let mock = Mock::given(method("GET"))
            .and(path(route))
            .respond_with(response);
        crate::runtime::block_on(mock.mount(&self.0));
    }

    /// The first call to `route` gets this answer; later ones get what is mounted after it.
    pub fn answer_once(&self, route: &str, status: u16, body: Value) {
        let response = ResponseTemplate::new(status).set_body_json(body);
        let mock = Mock::given(method("GET"))
            .and(path(route))
            .respond_with(response)
            .up_to_n_times(1);
        crate::runtime::block_on(mock.mount(&self.0));
    }

    /// A file to download, however often.
    pub fn file(&self, route: &str, bytes: Vec<u8>) {
        self.serve(route, bytes, u64::MAX);
    }

    /// The first download of `route` gets this; later ones get what is mounted after it.
    pub fn file_once(&self, route: &str, bytes: Vec<u8>) {
        self.serve(route, bytes, 1);
    }

    fn serve(&self, route: &str, bytes: Vec<u8>, times: u64) {
        let mock = Mock::given(method("GET"))
            .and(path(route))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(bytes))
            .up_to_n_times(times);
        crate::runtime::block_on(mock.mount(&self.0));
    }

    /// The signed-in user every page asks for.
    pub fn user(&self) {
        let user = json!({"id": 5, "login": "dev1", "firstname": "Dev", "lastname": "A"});
        self.answer("/users/current.json", 200, json!({ "user": user }));
    }

    /// Time entries of the current month: (day, issue, hours).
    pub fn entries(&self, entries: &[(u32, u32, f64)]) {
        let dated: Vec<_> = entries
            .iter()
            .map(|(day, issue, hours)| (day_of_month(*day), *issue, *hours))
            .collect();
        self.entries_on(&dated);
    }

    pub fn entries_on(&self, entries: &[(NaiveDate, u32, f64)]) {
        let entries: Vec<Value> = entries
            .iter()
            .enumerate()
            .map(|(n, (day, issue, hours))| {
                // Ids from 900, in the order given.
                json!({
                    "id": 900 + n, "project": {"id": 1, "name": "Dự án thử"}, "issue": {"id": issue},
                    "user": {"id": 5, "name": "Dev A"}, "activity": {"id": 9, "name": "Development"},
                    "hours": hours, "comments": "", "spent_on": day.to_string(),
                })
            })
            .collect();
        let total = entries.len();
        self.answer(
            "/time_entries.json",
            200,
            json!({"time_entries": entries, "total_count": total}),
        );
    }

    /// Issues (id, subject, parent), answered to any lookup.
    pub fn issues(&self, issues: &[(u32, &str, Option<u32>)]) {
        let name = |id: u32, name: &str| json!({"id": id, "name": name});
        let issues: Vec<Value> = issues
            .iter()
            .map(|(id, subject, parent)| {
                json!({
                    "id": id, "subject": subject, "project": name(1, "Dự án thử"), "tracker": name(2, "Task"),
                    "status": name(1, "New"), "author": name(5, "Dev A"), "parent": parent.map(|p| json!({"id": p})),
                })
            })
            .collect();
        let total = issues.len();
        self.answer(
            "/issues.json",
            200,
            json!({"issues": issues, "total_count": total}),
        );
    }

    /// GET requests received for `route`.
    pub fn asked(&self, route: &str) -> usize {
        let calls = crate::runtime::block_on(self.0.received_requests()).unwrap();
        let to_route = calls
            .iter()
            .filter(|c| c.url.path() == route && c.method.as_str() == "GET");
        to_route.count()
    }
}
