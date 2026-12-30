//! A Redmine that fails at random, before or after saving what it was sent (SC-003).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use chrono::{Days, NaiveDate};
use logtime_config::{Credentials, MemoryVault, Paths};
use logtime_engine::model::{OpStatus, PlanItem, Target, WritePlan};
use logtime_service::Service;
use serde_json::{Value, json};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

#[derive(Default)]
struct State {
    entries: Vec<Value>,
    seed: u64,
    faults: u32,
}

impl State {
    /// A fixed sequence, so a failure can be run again.
    fn roll(&mut self) -> u64 {
        self.seed = self
            .seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (self.seed >> 33) % 10
    }
}

#[derive(Clone, Default)]
struct Flaky(Arc<Mutex<State>>);

impl Respond for Flaky {
    fn respond(&self, request: &Request) -> ResponseTemplate {
        let mut state = self.0.lock().unwrap();
        let roll = state.roll();
        let posting = request.method.as_str() == "POST";
        // Writes fail far more often than reads; half of the failed writes were saved.
        let failing = if posting { roll < 4 } else { roll == 0 };
        if posting && (!failing || roll < 2) {
            let sent: Value = serde_json::from_slice(&request.body).unwrap();
            let sent = &sent["time_entry"];
            let id = state.entries.len() as u32 + 1;
            let named = json!({"id": 1, "name": "x"});
            state.entries.push(json!({
                "id": id, "project": named, "issue": {"id": sent["issue_id"]}, "user": named,
                "activity": named, "hours": sent["hours"], "comments": sent["comments"],
                "spent_on": sent["spent_on"],
            }));
        }
        if failing {
            state.faults += 1;
            return ResponseTemplate::new(if roll.is_multiple_of(2) { 500 } else { 503 });
        }
        if posting {
            let saved = state.entries.last().cloned();
            return ResponseTemplate::new(201).set_body_json(json!({ "time_entry": saved }));
        }
        let query: HashMap<_, _> = request.url.query_pairs().into_owned().collect();
        let found: Vec<&Value> = state
            .entries
            .iter()
            .filter(|e| {
                let day = e["spent_on"].as_str().unwrap();
                day >= query["from"].as_str() && day <= query["to"].as_str()
            })
            .collect();
        let total = found.len();
        ResponseTemplate::new(200)
            .set_body_json(json!({"time_entries": found, "total_count": total}))
    }
}

#[tokio::test]
async fn faults_never_duplicate() {
    let server = MockServer::start().await;
    let redmine = Flaky::default();
    let user = json!({"user": {"id": 5, "login": "dev1", "firstname": "Dev", "lastname": "A"}});
    Mock::given(method("GET"))
        .and(path("/users/current.json"))
        .respond_with(ResponseTemplate::new(200).set_body_json(user))
        .mount(&server)
        .await;
    Mock::given(path("/time_entries.json"))
        .respond_with(redmine.clone())
        .mount(&server)
        .await;
    let dir = tempfile::tempdir().unwrap();
    let service = Service::with_credentials(
        Paths::under(dir.path()),
        Credentials::with_vault(MemoryVault::default()),
    )
    .unwrap();
    service
        .connect(
            &server.uri(),
            "0123456789abcdef0123456789abcdef01234567",
            false,
        )
        .await
        .unwrap();

    let start = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
    let mut planned = 0;
    for write in 0..100u64 {
        let date = start.checked_add_days(Days::new(write)).unwrap();
        let items: Vec<PlanItem> = (0..2)
            .map(|n| PlanItem {
                id: format!("{write}-{n}"),
                date,
                target: Target::Issue {
                    issue_id: 7,
                    label: "#7".into(),
                },
                hours: 1.0,
                activity_id: Some(9),
                comments: format!("write {write} entry {n}"),
                kind: Default::default(),
            })
            .collect();
        planned += items.len();
        let plan = WritePlan {
            items,
            ..Default::default()
        };
        // A write refused as a whole recorded nothing, so it is simply sent again.
        let mut batch = loop {
            match service
                .write_plan(plan.clone(), "faults", &mut |_| {})
                .await
            {
                Ok(batch) => break batch,
                Err(failure) => assert_eq!(failure.kind, "server", "{failure:?}"),
            }
        };
        let mut retries = 0;
        while batch.ops.iter().any(|o| o.status != OpStatus::Done) {
            retries += 1;
            assert!(retries < 50, "never got through: {:?}", batch.ops);
            if let Ok(again) = service
                .retry_batch(batch.id, HashMap::new(), &mut |_| {})
                .await
            {
                batch = again;
            }
        }
    }

    let state = redmine.0.lock().unwrap();
    let mut comments: Vec<&str> = state
        .entries
        .iter()
        .map(|e| e["comments"].as_str().unwrap())
        .collect();
    comments.sort_unstable();
    comments.dedup();
    assert!(state.faults > 50, "the faults did happen: {}", state.faults);
    assert_eq!((state.entries.len(), comments.len()), (planned, planned));
}
