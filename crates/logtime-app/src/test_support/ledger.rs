//! The part of the fake Redmine that remembers what was logged.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::NaiveDate;
use serde_json::{Value, json};
use wiremock::matchers::path;
use wiremock::{Mock, Request, Respond, ResponseTemplate};

use super::{Issues, Redmine, is_id};

#[derive(Default)]
struct Book {
    entries: Vec<Value>,
    posts: usize,
    refuse: usize,
    delay: Duration,
    down: bool,
}

#[derive(Clone, Default)]
pub struct Ledger(Arc<Mutex<Book>>);

impl Ledger {
    /// POSTs received so far, refused ones included.
    pub fn posts(&self) -> usize {
        self.0.lock().unwrap().posts
    }

    pub fn entries(&self) -> Vec<Value> {
        self.0.lock().unwrap().entries.clone()
    }

    /// The next `n` POSTs are refused with a validation message.
    pub fn refuse(&self, n: usize) {
        self.0.lock().unwrap().refuse = n;
    }

    /// Marks these entries as annual leave.
    pub fn leave(&self, ids: &[u32]) {
        for entry in self.0.lock().unwrap().entries.iter_mut() {
            if ids.iter().any(|id| entry["id"] == *id) {
                entry["project"] = project_of(11);
            }
        }
    }

    /// Hours logged without the app.
    pub fn log(&self, day: NaiveDate, issue: u32, hours: f64) {
        let mut book = self.0.lock().unwrap();
        let id = book.entries.len() as u32 + 800;
        book.entries.push(json!({
            "id": id, "project": {"id": 1, "name": "Dự án thử"}, "issue": {"id": issue},
            "user": {"id": 5, "name": "Dev A"}, "activity": {"id": 9, "name": "Development"},
            "hours": hours, "comments": "", "spent_on": day,
        }));
    }

    /// Time entries cannot be read.
    pub fn down(&self, down: bool) {
        self.0.lock().unwrap().down = down;
    }

    pub fn slow(&self, delay: Duration) {
        self.0.lock().unwrap().delay = delay;
    }
}

/// The leave activity is only used in the leave project.
fn project_of(activity: u64) -> Value {
    match activity {
        11 => json!({"id": 108, "name": "Annual Leave"}),
        _ => json!({"id": 1, "name": "Dự án thử"}),
    }
}

impl Respond for Ledger {
    fn respond(&self, request: &Request) -> ResponseTemplate {
        let mut book = self.0.lock().unwrap();
        if request.method.as_str() == "POST" {
            book.posts += 1;
            let delay = book.delay;
            if book.refuse > 0 {
                book.refuse -= 1;
                return ResponseTemplate::new(422)
                    .set_body_json(json!({"errors": ["Hours is invalid"]}))
                    .set_delay(delay);
            }
            let sent: Value = serde_json::from_slice(&request.body).unwrap();
            let sent = &sent["time_entry"];
            let id = book.entries.len() as u32 + 700;
            let entry = json!({
                "id": id, "project": project_of(sent["activity_id"].as_u64().unwrap_or_default()),
                "issue": {"id": sent["issue_id"]},
                "user": {"id": 5, "name": "Dev A"},
                "activity": {"id": sent["activity_id"], "name": "Hoạt động"},
                "hours": sent["hours"], "comments": sent["comments"], "spent_on": sent["spent_on"],
            });
            book.entries.push(entry.clone());
            return ResponseTemplate::new(201)
                .set_body_json(json!({ "time_entry": entry }))
                .set_delay(delay);
        }
        if book.down {
            return ResponseTemplate::new(503);
        }
        let query: HashMap<_, _> = request.url.query_pairs().into_owned().collect();
        let in_range = |e: &&Value| {
            let day = e["spent_on"].as_str().unwrap_or_default();
            query.get("from").is_none_or(|f| day >= f.as_str())
                && query.get("to").is_none_or(|t| day <= t.as_str())
                && query
                    .get("project_id")
                    .is_none_or(|p| is_id(&e["project"]["id"], p))
        };
        let found: Vec<&Value> = book.entries.iter().filter(in_range).collect();
        let total = found.len();
        ResponseTemplate::new(200)
            .set_body_json(json!({"time_entries": found, "total_count": total}))
    }
}

impl Redmine {
    /// Time entries that stay once logged.
    pub fn ledger(&self) -> Ledger {
        let ledger = Ledger::default();
        let mock = Mock::given(path("/time_entries.json")).respond_with(ledger.clone());
        crate::runtime::block_on(mock.mount(&self.0));
        ledger
    }

    /// A ledger that starts with these entries: (day, issue, hours, comment).
    pub fn logged(&self, entries: &[(NaiveDate, u32, f64, &str)]) -> Ledger {
        let ledger = self.ledger();
        let known = entries.iter().enumerate().map(|(n, (day, issue, hours, comment))| {
            json!({
                "id": 600 + n, "project": {"id": 1, "name": "Dự án thử"}, "issue": {"id": issue},
                "user": {"id": 5, "name": "Dev A"}, "activity": {"id": 9, "name": "Development"},
                "hours": hours, "comments": comment, "spent_on": day,
            })
        });
        ledger.0.lock().unwrap().entries = known.collect();
        ledger
    }

    /// What is needed to log work: the issues of `issue_book`, activities and trackers.
    pub fn work(&self) -> Issues {
        let name = |id: u32, name: &str| json!({"id": id, "name": name});
        let activities = json!([{"id": 9, "name": "Development", "is_default": true},
            {"id": 10, "name": "Meeting"}, {"id": 11, "name": "Annual leave"}]);
        self.answer(
            "/enumerations/time_entry_activities.json",
            200,
            json!({ "time_entry_activities": activities }),
        );
        let trackers = json!([name(2, "Task"), name(3, "Bug")]);
        self.answer("/trackers.json", 200, json!({ "trackers": trackers }));
        self.issue_book()
    }
}
