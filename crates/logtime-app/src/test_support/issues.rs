//! The fake Redmine's issues: found by name, number or parent, created and renamed.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use logtime_core::find::fold;
use serde_json::{Value, json};
use wiremock::matchers::path_regex;
use wiremock::{Mock, Request, Respond, ResponseTemplate};

use super::{Redmine, is_id};

#[derive(Default)]
struct Book {
    issues: Vec<Value>,
    needs_field: bool,
}

#[derive(Clone, Default)]
pub struct Issues(Arc<Mutex<Book>>);

pub fn issue(id: u32, subject: &str, parent: Option<u32>) -> Value {
    let name = |id: u32, name: &str| json!({"id": id, "name": name});
    json!({"id": id, "subject": subject, "project": name(1, "Dự án thử"), "tracker": name(2, "Task"),
           "status": name(1, "New"), "author": name(5, "Dev A"), "parent": parent.map(|p| json!({"id": p}))})
}

impl Issues {
    pub fn add(&self, id: u32, subject: &str, parent: Option<u32>) {
        self.0
            .lock()
            .unwrap()
            .issues
            .push(issue(id, subject, parent));
    }

    /// An issue of another project.
    pub fn add_in(&self, project: u32, id: u32, subject: &str, parent: Option<u32>) {
        let mut new = issue(id, subject, parent);
        new["project"] = json!({"id": project, "name": format!("Dự án {project}")});
        self.0.lock().unwrap().issues.push(new);
    }

    /// New sub-tasks are refused without "Epic type"; #44 has it.
    pub fn need_a_field(&self) {
        let mut book = self.0.lock().unwrap();
        book.needs_field = true;
        for issue in book.issues.iter_mut().filter(|i| i["id"] == 44) {
            issue["custom_fields"] = json!([{"id": 4, "name": "Epic type", "value": "Backend"}]);
        }
    }

    pub fn subject(&self, id: u32) -> String {
        let book = self.0.lock().unwrap();
        let found = book.issues.iter().find(|i| i["id"] == id);
        found.unwrap()["subject"].as_str().unwrap().to_string()
    }

    /// Issues created by the app, as Redmine keeps them.
    pub fn created(&self) -> Vec<Value> {
        let book = self.0.lock().unwrap();
        let new = book
            .issues
            .iter()
            .filter(|i| i["id"].as_u64().unwrap() >= 500);
        new.cloned().collect()
    }
}

impl Respond for Issues {
    fn respond(&self, request: &Request) -> ResponseTemplate {
        let mut book = self.0.lock().unwrap();
        let path = request.url.path();
        let number = path
            .strip_prefix("/issues/")
            .and_then(|p| p.strip_suffix(".json"));
        let number: Option<u64> = number.and_then(|n| n.parse().ok());
        let ok = |body: Value| ResponseTemplate::new(200).set_body_json(body);
        let sent = || {
            let body: Value = serde_json::from_slice(&request.body).unwrap();
            body["issue"].clone()
        };
        match (request.method.as_str(), number) {
            ("GET", Some(id)) => match book.issues.iter().find(|i| i["id"] == id) {
                Some(found) => ok(json!({ "issue": found })),
                None => ResponseTemplate::new(404),
            },
            ("PUT", Some(id)) => {
                let sent = sent();
                if let Some(found) = book.issues.iter_mut().find(|i| i["id"] == id) {
                    found["subject"] = sent["subject"].clone();
                }
                ResponseTemplate::new(204)
            }
            ("POST", None) => {
                let sent = sent();
                let fields = &sent["custom_fields"];
                if book.needs_field && fields.as_array().is_none_or(Vec::is_empty) {
                    let errors = json!({"errors": ["Epic type cannot be blank"]});
                    return ResponseTemplate::new(422).set_body_json(errors);
                }
                let id = 500
                    + book
                        .issues
                        .iter()
                        .filter(|i| i["id"].as_u64() >= Some(500))
                        .count();
                let parent = sent["parent_issue_id"].as_u64().map(|p| p as u32);
                let mut new = issue(id as u32, sent["subject"].as_str().unwrap(), parent);
                new["custom_fields"] = json!(fields.as_array().cloned().unwrap_or_default());
                new["start_date"] = sent["start_date"].clone();
                book.issues.push(new.clone());
                ResponseTemplate::new(201).set_body_json(json!({ "issue": new }))
            }
            _ => {
                let query: HashMap<_, _> = request.url.query_pairs().into_owned().collect();
                let asked = |name: &str| query.get(name).cloned();
                let listed = |i: &&Value| {
                    // As MySQL compares: without case or accents.
                    let subject = fold(i["subject"].as_str().unwrap());
                    let named = asked("subject")
                        .is_none_or(|s| subject.contains(&fold(s.trim_start_matches('~'))));
                    let numbered = asked("issue_id")
                        .is_none_or(|ids| ids.split(',').any(|id| is_id(&i["id"], id)));
                    let below = asked("parent_id").is_none_or(|p| match p.as_str() {
                        "!*" => i["parent"].is_null(),
                        id => is_id(&i["parent"]["id"], id),
                    });
                    let inside = asked("project_id").is_none_or(|p| is_id(&i["project"]["id"], &p));
                    named && numbered && below && inside
                };
                let found: Vec<&Value> = book.issues.iter().filter(listed).collect();
                ok(json!({"total_count": found.len(), "issues": found}))
            }
        }
    }
}

impl Redmine {
    /// Parents #42 and #43, and #44, the user's sub-task of #42.
    pub fn issue_book(&self) -> Issues {
        let issues = Issues::default();
        issues.add(42, "Quản lý công nợ", None);
        issues.add(43, "Module Sự kiện", None);
        issues.add(44, "Sửa giao diện công nợ", Some(42));
        let mock = Mock::given(path_regex(r"^/issues(/\d+)?\.json$")).respond_with(issues.clone());
        crate::runtime::block_on(mock.mount(&self.0));
        issues
    }
}
