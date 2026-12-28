//! Writing again what an earlier batch could not: the earlier ops are retired,
//! so retrying that batch later does not log the same work twice.

use redmine_client::RedmineClient;

use crate::exec::{is_entry_of, same_server};
use crate::model::{Op, OpPayload, OpStatus, PlanItem, Target, WritePlan};
use crate::store::{Store, UnfinishedOp};
use crate::{Error, Result};

/// Finds the unfinished ops of earlier batches that `plan` writes again: the
/// ones it names (`WritePlan::replaces`), and entries that are the same.
///
/// An op whose request may have reached Redmine is looked up there first. When
/// it did, or when the op was retried meanwhile, this fails: writing the plan
/// would log that work twice.
pub async fn find_replaced(
    store: &Store,
    client: &RedmineClient,
    plan: &WritePlan,
    current_url: &str,
) -> Result<Vec<i64>> {
    let unfinished: Vec<UnfinishedOp> = store
        .unfinished_ops()?
        .into_iter()
        .filter(|u| same_server(&u.redmine_url, current_url))
        .collect();

    let mut found: Vec<&UnfinishedOp> = Vec::new();
    // Items whose earlier op is known; the others are compared below.
    let mut named: Vec<String> = Vec::new();
    for id in &plan.replaces {
        if let Some(u) = unfinished.iter().find(|u| u.op.id == *id) {
            if let Some(item) = entry_item(&u.op) {
                named.push(item.id.clone());
                found.push(u);
            }
        } else if let Some((_, op)) = store.op(*id)?
            && op.status == OpStatus::Done
            && let Some(item) = entry_item(&op)
        {
            return Err(already_there(item));
        }
    }
    for item in plan.items.iter().filter(|i| !named.contains(&i.id)) {
        let same = unfinished.iter().find(|u| {
            entry_item(&u.op).is_some_and(|old| is_same(old, item))
                && !found.iter().any(|f| f.op.id == u.op.id)
        });
        found.extend(same);
    }

    adopt_subtasks(store, client, plan, &unfinished, &found).await?;
    for u in found.iter().filter(|u| u.uncertain) {
        let Some(item) = entry_item(&u.op) else {
            continue;
        };
        if let Some(entry_id) = entry_on_redmine(store, client, item).await? {
            store.set_op(u.op.id, OpStatus::Done, Some(entry_id), None)?;
            return Err(already_there(item));
        }
    }
    Ok(found.iter().map(|u| u.op.id).collect())
}

/// Retires those ops, once the new batch is recorded. A sub-task goes with the
/// last entry that needed it.
pub fn retire(store: &Store, ops: &[i64]) -> Result<()> {
    for id in ops {
        store.set_op(*id, OpStatus::Replaced, None, None)?;
        let Some((batch, op)) = store.op(*id)? else {
            continue;
        };
        let Some(key) = entry_item(&op).and_then(subtask_key) else {
            continue;
        };
        let needed = batch.ops.iter().any(|o| {
            o.status != OpStatus::Replaced
                && entry_item(o)
                    .and_then(subtask_key)
                    .is_some_and(|k| k == key)
        });
        for o in &batch.ops {
            if let OpPayload::CreateSubtask(sub) = &o.payload
                && sub.key == key
                && !needed
                && is_unfinished(o.status)
            {
                store.set_op(o.id, OpStatus::Replaced, None, None)?;
            }
        }
    }
    Ok(())
}

/// Sub-tasks the plan creates again although an unclear failure did create
/// them: remembered, so the new batch logs on them.
async fn adopt_subtasks(
    store: &Store,
    client: &RedmineClient,
    plan: &WritePlan,
    unfinished: &[UnfinishedOp],
    found: &[&UnfinishedOp],
) -> Result<()> {
    for u in unfinished.iter().filter(|u| u.uncertain) {
        let OpPayload::CreateSubtask(sub) = &u.op.payload else {
            continue;
        };
        let again = plan.subtask(&sub.key).is_some()
            && found.iter().any(|f| f.batch_id == u.batch_id)
            && store.subtask_issue(&sub.key)?.is_none();
        if !again {
            continue;
        }
        let children = client.children(sub.parent_id).await?;
        if let Some(issue) = children.iter().find(|c| c.subject == sub.subject) {
            store.save_subtask(&sub.key, issue.id, u.batch_id)?;
        }
    }
    Ok(())
}

/// The entry Redmine holds for `item`, leaving out those other ops created.
async fn entry_on_redmine(
    store: &Store,
    client: &RedmineClient,
    item: &PlanItem,
) -> Result<Option<u32>> {
    let issue_id = match &item.target {
        Target::Issue { issue_id, .. } => *issue_id,
        Target::NewSubtask { key } => match store.subtask_issue(key)? {
            Some(id) => id,
            None => return Ok(None),
        },
    };
    let written = store.written_entries()?;
    let same_day = client.my_time_entries(item.date, item.date).await?;
    Ok(same_day
        .iter()
        .find(|e| !written.contains(&e.id) && is_entry_of(e, item, issue_id))
        .map(|e| e.id))
}

fn already_there(item: &PlanItem) -> Error {
    let what = match &item.target {
        Target::Issue { label, .. } => label.as_str(),
        Target::NewSubtask { .. } => item.comments.as_str(),
    };
    Error::Invalid(format!(
        "Logtime {}h ngày {} ({what}) đã có trên Redmine từ lần ghi trước. Bỏ mục này rồi ghi lại để không bị trùng.",
        item.hours,
        item.date.format("%d/%m/%Y"),
    ))
}

fn entry_item(op: &Op) -> Option<&PlanItem> {
    match &op.payload {
        OpPayload::CreateTimeEntry(item) => Some(item),
        _ => None,
    }
}

fn subtask_key(item: &PlanItem) -> Option<&str> {
    match &item.target {
        Target::NewSubtask { key } => Some(key),
        Target::Issue { .. } => None,
    }
}

fn is_unfinished(status: OpStatus) -> bool {
    matches!(
        status,
        OpStatus::Failed | OpStatus::Pending | OpStatus::Running
    )
}

/// The same work: day, issue (whatever its label), hours and comment.
fn is_same(a: &PlanItem, b: &PlanItem) -> bool {
    let target = match (&a.target, &b.target) {
        (Target::Issue { issue_id: x, .. }, Target::Issue { issue_id: y, .. }) => x == y,
        (x, y) => x == y,
    };
    target && a.date == b.date && (a.hours - b.hours).abs() < 1e-6 && a.comments == b.comments
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exec::run_batch;
    use crate::model::{Batch, ItemKind, Op, OpStatus, PlanItem, SubtaskDraft, Target};
    use crate::plan::build_ops;
    use chrono::NaiveDate;
    use redmine_client::ClientOptions;
    use serde_json::json;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn item(id: &str, issue_id: u32, hours: f64) -> PlanItem {
        PlanItem {
            id: id.into(),
            date: NaiveDate::from_ymd_opt(2026, 10, 29).unwrap(),
            target: Target::Issue {
                issue_id,
                label: format!("#{issue_id}"),
            },
            hours,
            activity_id: Some(9),
            comments: "Daily".into(),
            kind: ItemKind::Work,
        }
    }

    fn plan(items: Vec<PlanItem>) -> WritePlan {
        WritePlan {
            items,
            ..Default::default()
        }
    }

    /// One item on a new sub-task "k1" of #1.
    fn subtask_plan(items: &[(&str, f64)]) -> WritePlan {
        WritePlan {
            subtasks: vec![SubtaskDraft {
                key: "k1".into(),
                parent_id: 1,
                parent_subject: String::new(),
                project_id: 3,
                project_name: String::new(),
                tracker_id: 4,
                subject: "Sửa feedback".into(),
                start_date: None,
                custom_fields: vec![],
            }],
            items: items
                .iter()
                .map(|(id, hours)| PlanItem {
                    target: Target::NewSubtask { key: "k1".into() },
                    ..item(id, 0, *hours)
                })
                .collect(),
            ..Default::default()
        }
    }

    async fn setup() -> (MockServer, Store, RedmineClient) {
        let server = MockServer::start().await;
        let client = RedmineClient::new(&server.uri(), "k", ClientOptions::default()).unwrap();
        (server, Store::open_in_memory().unwrap(), client)
    }

    /// Writes `plan` while Redmine answers every POST with `status`.
    async fn failed_batch(
        server: &MockServer,
        store: &Store,
        client: &RedmineClient,
        plan: &WritePlan,
        status: u16,
    ) -> Batch {
        let guard = Mock::given(method("POST"))
            .respond_with(
                ResponseTemplate::new(status).set_body_json(json!({"errors": ["Issue is closed"]})),
            )
            .mount_as_scoped(server)
            .await;
        let id = store
            .create_batch("test", &server.uri(), &build_ops(plan).unwrap())
            .unwrap();
        let batch = run_batch(store, client, id, &server.uri(), 7, &mut |_: &Op| {})
            .await
            .unwrap();
        drop(guard);
        assert!(batch.ops.iter().all(|o| o.status == OpStatus::Failed));
        batch
    }

    async fn redmine_holds(server: &MockServer, entries: serde_json::Value) {
        let total = entries.as_array().unwrap().len();
        Mock::given(method("GET"))
            .and(path("/time_entries.json"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(json!({"time_entries": entries, "total_count": total})),
            )
            .mount(server)
            .await;
    }

    fn entry(id: u32, issue: u32, hours: f64) -> serde_json::Value {
        json!({"id": id, "project": {"id": 3, "name": "ABC"}, "issue": {"id": issue},
               "user": {"id": 7, "name": "Me"}, "activity": {"id": 9, "name": "Dev"},
               "hours": hours, "comments": "Daily", "spent_on": "2026-10-29"})
    }

    #[tokio::test]
    async fn entry_written_again_with_changes_is_not_retried() {
        let (server, store, client) = setup().await;
        let old = failed_batch(
            &server,
            &store,
            &client,
            &plan(vec![item("a", 9, 0.5), item("b", 10, 1.0)]),
            422,
        )
        .await;

        let again = WritePlan {
            replaces: vec![old.ops[0].id],
            ..plan(vec![item("a", 12, 2.0)])
        };
        let ops = find_replaced(&store, &client, &again, &server.uri())
            .await
            .unwrap();
        retire(&store, &ops).unwrap();

        let old = store.batch(old.id).unwrap();
        assert_eq!(old.ops[0].status, OpStatus::Replaced);
        assert_eq!(old.ops[1].status, OpStatus::Failed);
        // Only the other one is left to retry.
        assert_eq!(store.reset_failed(old.id).unwrap(), 1);
    }

    #[tokio::test]
    async fn same_entry_written_again_is_recognised_without_being_told() {
        let (server, store, client) = setup().await;
        let old = failed_batch(
            &server,
            &store,
            &client,
            &plan(vec![item("a", 9, 0.5), item("b", 9, 1.0)]),
            422,
        )
        .await;
        // e.g. recurring work filled again, or the app closed in between.
        let again = plan(vec![item("other", 9, 0.5)]);
        let ops = find_replaced(&store, &client, &again, &server.uri())
            .await
            .unwrap();
        assert_eq!(ops, vec![old.ops[0].id]);
    }

    #[tokio::test]
    async fn entry_of_an_interrupted_batch_is_recognised() {
        let (server, store, client) = setup().await;
        let again = plan(vec![item("a", 9, 0.5)]);
        let id = store
            .create_batch("test", &server.uri(), &build_ops(&again).unwrap())
            .unwrap();
        let ops = find_replaced(&store, &client, &again, &server.uri())
            .await
            .unwrap();
        assert_eq!(ops, vec![store.batch(id).unwrap().ops[0].id]);
    }

    #[tokio::test]
    async fn another_redmine_keeps_its_failed_entries() {
        let (server, store, client) = setup().await;
        let again = plan(vec![item("a", 9, 0.5)]);
        failed_batch(&server, &store, &client, &again, 422).await;
        let ops = find_replaced(&store, &client, &again, "http://other.example")
            .await
            .unwrap();
        assert!(ops.is_empty());
    }

    #[tokio::test]
    async fn entry_that_did_reach_redmine_is_not_written_again() {
        let (server, store, client) = setup().await;
        let old = failed_batch(
            &server,
            &store,
            &client,
            &plan(vec![item("a", 9, 0.5)]),
            502,
        )
        .await;
        redmine_holds(&server, json!([entry(502, 9, 0.5)])).await;

        // The user changed the hours, so only the old op tells it is there.
        let again = WritePlan {
            replaces: vec![old.ops[0].id],
            ..plan(vec![item("a", 9, 2.0)])
        };
        let refused = find_replaced(&store, &client, &again, &server.uri())
            .await
            .unwrap_err()
            .to_string();
        assert!(refused.contains("29/10/2026"), "{refused}");
        let op = &store.batch(old.id).unwrap().ops[0];
        assert_eq!((op.status, op.result_id), (OpStatus::Done, Some(502)));
    }

    #[tokio::test]
    async fn uncertain_entry_redmine_does_not_have_is_replaced() {
        let (server, store, client) = setup().await;
        let again = plan(vec![item("a", 9, 0.5)]);
        let old = failed_batch(&server, &store, &client, &again, 502).await;
        // 501 belongs to a batch that did succeed: it proves nothing here.
        let done = store
            .create_batch("test", &server.uri(), &build_ops(&again).unwrap())
            .unwrap();
        let op = store.batch(done).unwrap().ops[0].id;
        store.set_op(op, OpStatus::Done, Some(501), None).unwrap();
        redmine_holds(&server, json!([entry(501, 9, 0.5)])).await;

        let ops = find_replaced(&store, &client, &again, &server.uri())
            .await
            .unwrap();
        assert_eq!(ops, vec![old.ops[0].id]);
    }

    #[tokio::test]
    async fn entry_retried_from_the_history_is_not_written_again() {
        let (server, store, client) = setup().await;
        let old = failed_batch(
            &server,
            &store,
            &client,
            &plan(vec![item("a", 9, 0.5)]),
            422,
        )
        .await;
        store
            .set_op(old.ops[0].id, OpStatus::Done, Some(501), None)
            .unwrap();
        let again = WritePlan {
            replaces: vec![old.ops[0].id],
            ..plan(vec![item("a", 9, 0.5)])
        };
        assert!(
            find_replaced(&store, &client, &again, &server.uri())
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn subtask_is_retired_with_its_last_entry() {
        let (server, store, client) = setup().await;
        let old = failed_batch(
            &server,
            &store,
            &client,
            &subtask_plan(&[("a", 1.0), ("b", 2.0)]),
            422,
        )
        .await;
        let status = || store.batch(old.id).unwrap().ops[0].status;
        retire(&store, &[old.ops[1].id]).unwrap();
        assert_eq!(status(), OpStatus::Failed, "b still needs it");
        retire(&store, &[old.ops[2].id]).unwrap();
        assert_eq!(status(), OpStatus::Replaced);
    }

    #[tokio::test]
    async fn subtask_that_did_reach_redmine_is_used_again() {
        let (server, store, client) = setup().await;
        let again = subtask_plan(&[("a", 1.0)]);
        failed_batch(&server, &store, &client, &again, 502).await;
        Mock::given(method("GET"))
            .and(path("/issues.json"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "issues": [{"id": 77, "subject": "Sửa feedback",
                            "project": {"id": 3, "name": "ABC"},
                            "tracker": {"id": 4, "name": "Task"},
                            "status": {"id": 1, "name": "New"},
                            "author": {"id": 7, "name": "Me"},
                            "parent": {"id": 1}}],
                "total_count": 1
            })))
            .mount(&server)
            .await;
        find_replaced(&store, &client, &again, &server.uri())
            .await
            .unwrap();
        assert_eq!(store.subtask_issue("k1").unwrap(), Some(77));
    }
}
