//! Custom fields Redmine requires on a new sub-task (e.g. "Epic type").
//!
//! Only admins can list custom field definitions, so the app learns them from
//! issues: when Redmine refuses a sub-task, the fields its message names are
//! looked up on similar issues, with the values used there. The parent task's
//! value is suggested and the user can pick another. Which fields are needed is
//! remembered per project and tracker, so the next write shows them up front.

use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap};

use redmine_client::{CustomField, Issue, RedmineClient};
use serde::{Deserialize, Serialize};

use crate::Result;
use crate::model::{Batch, OpPayload, OpStatus, SubtaskDraft};
use crate::store::Store;

const KV_KEY: &str = "subtask_fields";
/// Refused values, by Redmine address.
const REFUSED_KEY: &str = "refused_field_values";

type Memory = BTreeMap<String, Vec<CustomField>>;

/// A sub-task to look fields up for, with Redmine's refusal if there was one.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct FieldRequest {
    pub subtask: SubtaskDraft,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct FieldOption {
    pub value: serde_json::Value,
    /// An issue that has this value (some field types only expose an id);
    /// None for a value from the field's own list.
    pub issue_id: Option<u32>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct FieldChoice {
    pub id: u32,
    pub name: String,
    /// Suggested value, for the user to confirm.
    pub value: Option<serde_json::Value>,
    pub options: Vec<FieldOption>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SubtaskFields {
    pub key: String,
    pub fields: Vec<FieldChoice>,
}

fn memory_key(url: &str, sub: &SubtaskDraft) -> String {
    format!("{}|{}|{}", normalized(url), sub.project_id, sub.tracker_id)
}

fn normalized(url: &str) -> String {
    url.trim().trim_end_matches('/').to_lowercase()
}

/// The fields each sub-task needs: those named in its error or in an earlier
/// refusal for the same tracker, plus those remembered from accepted writes.
/// Sub-tasks needing none are left out, and Redmine is not asked for them.
pub async fn subtask_fields(
    store: &Store,
    client: &RedmineClient,
    url: &str,
    requests: &[FieldRequest],
) -> Result<Vec<SubtaskFields>> {
    let memory: Memory = store.get_json(KV_KEY)?.unwrap_or_default();
    let refusals = past_refusals(store, url)?;
    let refused = refused_values(store, url)?;
    let mut families: HashMap<u32, Vec<Issue>> = HashMap::new();
    let mut recent: HashMap<(u32, u32), Vec<Issue>> = HashMap::new();
    let mut values: HashMap<u32, Vec<(String, Option<u32>)>> = HashMap::new();
    let mut found = Vec::new();
    for FieldRequest { subtask, error } in requests {
        let remembered = memory
            .get(&memory_key(url, subtask))
            .map(Vec::as_slice)
            .unwrap_or_default();
        let errors: Vec<&str> = error
            .iter()
            .chain(
                refusals
                    .iter()
                    .filter(|(tracker, _)| *tracker == subtask.tracker_id)
                    .map(|(_, e)| e),
            )
            .map(String::as_str)
            .collect();
        let elsewhere = accepted_elsewhere(&memory, url, subtask);
        if errors.is_empty() && remembered.is_empty() && elsewhere.is_empty() {
            continue;
        }

        // The closest issues first: the parent, its sub-tasks, then the
        // project's latest issues with the same tracker.
        if let Entry::Vacant(slot) = families.entry(subtask.parent_id) {
            let mut family: Vec<Issue> = visible(client.issue(subtask.parent_id).await)?
                .into_iter()
                .collect();
            family.extend(visible(client.children(subtask.parent_id).await)?.unwrap_or_default());
            slot.insert(family);
        }
        let place = (subtask.project_id, subtask.tracker_id);
        if let Entry::Vacant(slot) = recent.entry(place) {
            let latest = client.recent_tracker_issues(place.0, place.1).await;
            slot.insert(visible(latest)?.unwrap_or_default());
        }
        let samples: Vec<&Issue> = families[&subtask.parent_id]
            .iter()
            .filter(|i| {
                i.id == subtask.parent_id
                    || (i.tracker.id == subtask.tracker_id && i.project.id == subtask.project_id)
            })
            .chain(&recent[&place])
            .collect();

        let mut fields = choices(subtask, &errors, remembered, &elsewhere, &samples, &refused);
        for field in &mut fields {
            if let Entry::Vacant(slot) = values.entry(field.id) {
                let all = client.custom_field_values(field.id).await;
                slot.insert(visible(all)?.unwrap_or_default());
            }
            add_options(field, &values[&field.id]);
            let id = field.id;
            field
                .options
                .retain(|o| !is_refused(&refused, id, &o.value));
        }
        if !fields.is_empty() {
            found.push(SubtaskFields {
                key: subtask.key.clone(),
                fields,
            });
        }
    }
    Ok(found)
}

/// An issue or project the user cannot see only means fewer examples.
fn visible<T>(answer: redmine_client::Result<T>) -> Result<Option<T>> {
    match answer {
        Ok(v) => Ok(Some(v)),
        Err(redmine_client::Error::NotFound(_) | redmine_client::Error::Forbidden) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// Values Redmine refused, by field: issues keep values that have since been
/// taken off the field's list, and those can no longer be used.
type Refused = Vec<(u32, serde_json::Value)>;

fn is_refused(refused: &Refused, id: u32, value: &serde_json::Value) -> bool {
    refused.iter().any(|(i, v)| *i == id && v == value)
}

/// A refusal naming a field that was sent with a value is about that value.
fn refused_in(batch: &Batch) -> Refused {
    let mut refused = Refused::new();
    for op in &batch.ops {
        let (OpPayload::CreateSubtask(sub), OpStatus::Failed, Some(error)) =
            (&op.payload, op.status, &op.error)
        else {
            continue;
        };
        if !error.starts_with(redmine_client::VALIDATION_PREFIX) {
            continue;
        }
        let sent: Vec<&CustomField> = sub.custom_fields.iter().filter(|f| !f.is_blank()).collect();
        let known: Vec<(u32, &str)> = sent.iter().map(|f| (f.id, f.name.as_str())).collect();
        let named = named_in(error, &known);
        for f in sent.into_iter().filter(|f| named.contains(&f.id)) {
            if !is_refused(&refused, f.id, &f.value) {
                refused.push((f.id, f.value.clone()));
            }
        }
    }
    refused
}

fn refused_values(store: &Store, url: &str) -> Result<Refused> {
    let kept: HashMap<String, Refused> = store.get_json(REFUSED_KEY)?.unwrap_or_default();
    let mut refused = kept.get(&normalized(url)).cloned().unwrap_or_default();
    for batch in store.list_batches(50)? {
        if normalized(&batch.redmine_url) == normalized(url) {
            refused.extend(refused_in(&batch));
        }
    }
    Ok(refused)
}

/// Tracker and message of each sub-task this Redmine refused lately.
fn past_refusals(store: &Store, url: &str) -> Result<Vec<(u32, String)>> {
    let mut refusals = Vec::new();
    for batch in store.list_batches(50)? {
        if normalized(&batch.redmine_url) != normalized(url) {
            continue;
        }
        for op in batch.ops {
            if let (OpPayload::CreateSubtask(sub), OpStatus::Failed, Some(error)) =
                (op.payload, op.status, op.error)
            {
                let refusal = (sub.tracker_id, error);
                if refusal.1.starts_with(redmine_client::VALIDATION_PREFIX)
                    && !refusals.contains(&refusal)
                {
                    refusals.push(refusal);
                }
            }
        }
    }
    Ok(refusals)
}

/// Fields accepted with this tracker in any project. Only their ids: the
/// value to suggest comes from this project's issues.
fn accepted_elsewhere(memory: &Memory, url: &str, sub: &SubtaskDraft) -> Vec<u32> {
    let (url, tracker) = (
        format!("{}|", normalized(url)),
        format!("|{}", sub.tracker_id),
    );
    memory
        .iter()
        .filter(|(key, _)| key.starts_with(&url) && key.ends_with(&tracker))
        .flat_map(|(_, fields)| fields.iter().map(|f| f.id))
        .collect()
}

fn choices(
    sub: &SubtaskDraft,
    errors: &[&str],
    remembered: &[CustomField],
    elsewhere: &[u32],
    samples: &[&Issue],
    refused: &Refused,
) -> Vec<FieldChoice> {
    let mut known: Vec<(u32, &str)> = Vec::new();
    for f in remembered
        .iter()
        .chain(samples.iter().flat_map(|i| &i.custom_fields))
    {
        if !known.iter().any(|(id, _)| *id == f.id) {
            known.push((f.id, &f.name));
        }
    }
    let mut needed: Vec<u32> = errors.iter().flat_map(|e| named_in(e, &known)).collect();
    needed.extend(elsewhere);
    needed.extend(remembered.iter().map(|f| f.id));
    known
        .into_iter()
        .filter(|(id, _)| needed.contains(id))
        .map(|(id, name)| {
            let mut options: Vec<FieldOption> = Vec::new();
            for issue in samples {
                for f in issue.custom_fields.iter().filter(|f| f.id == id) {
                    if !f.is_blank()
                        && !is_refused(refused, id, &f.value)
                        && !options.iter().any(|o| o.value == f.value)
                    {
                        options.push(FieldOption {
                            value: f.value.clone(),
                            issue_id: Some(issue.id),
                        });
                    }
                }
            }
            let of = |fields: &[CustomField]| {
                fields
                    .iter()
                    .find(|f| f.id == id && !f.is_blank() && !is_refused(refused, id, &f.value))
                    .map(|f| f.value.clone())
            };
            // The parent task decides; a value from other parents is a fallback.
            let family = |i: &&&Issue| {
                i.id == sub.parent_id || i.parent.as_ref().is_some_and(|p| p.id == sub.parent_id)
            };
            let value = of(&sub.custom_fields)
                .or_else(|| {
                    samples
                        .iter()
                        .filter(family)
                        .find_map(|i| of(&i.custom_fields))
                })
                .or_else(|| of(remembered))
                .or_else(|| options.first().map(|o| o.value.clone()));
            FieldChoice {
                id,
                name: name.to_string(),
                value,
                options,
            }
        })
        .collect()
}

/// Completes the options with the field's other values, wherever they are used.
fn add_options(field: &mut FieldChoice, values: &[(String, Option<u32>)]) {
    // A field that takes several values holds a list, so does each option.
    let several = field.options.iter().any(|o| o.value.is_array());
    for (text, issue_id) in values {
        let value = if several {
            serde_json::json!([text])
        } else {
            serde_json::json!(text)
        };
        if !field.options.iter().any(|o| o.value == value) {
            field.options.push(FieldOption {
                value,
                issue_id: *issue_id,
            });
        }
    }
}

/// Fields a refusal is about. Redmine's messages are "<field name> <reason>"
/// in the user's language, joined with "; ", so only the name is matched.
fn named_in(error: &str, known: &[(u32, &str)]) -> Vec<u32> {
    let plain = |s: &str| {
        let words: Vec<&str> = s.split_whitespace().collect();
        words.join(" ").to_lowercase()
    };
    let list = error
        .strip_prefix(redmine_client::VALIDATION_PREFIX)
        .unwrap_or(error);
    list.split("; ")
        .filter_map(|message| {
            let message = plain(message);
            known
                .iter()
                .map(|(id, name)| (id, plain(name)))
                .filter(|(_, name)| !name.is_empty() && message.starts_with(&format!("{name} ")))
                .max_by_key(|(_, name)| name.len())
                .map(|(id, _)| *id)
        })
        .collect()
}

/// Remembers the values Redmine accepted, for the next sub-tasks of the same
/// project and tracker, and those it refused (a retry clears them from the batch).
pub fn remember(store: &Store, batch: &Batch) -> Result<()> {
    let refused = refused_in(batch);
    if !refused.is_empty() {
        let mut kept: HashMap<String, Refused> = store.get_json(REFUSED_KEY)?.unwrap_or_default();
        let list = kept.entry(normalized(&batch.redmine_url)).or_default();
        for (id, value) in refused {
            if !is_refused(list, id, &value) {
                list.push((id, value));
            }
        }
        store.set_json(REFUSED_KEY, &kept)?;
    }
    let accepted: Vec<&SubtaskDraft> = batch
        .ops
        .iter()
        .filter(|o| o.status == OpStatus::Done)
        .filter_map(|o| match &o.payload {
            OpPayload::CreateSubtask(s) if !s.custom_fields.is_empty() => Some(s),
            _ => None,
        })
        .collect();
    if accepted.is_empty() {
        return Ok(());
    }
    let mut memory: Memory = store.get_json(KV_KEY)?.unwrap_or_default();
    for sub in accepted {
        memory.insert(
            memory_key(&batch.redmine_url, sub),
            sub.custom_fields.clone(),
        );
    }
    store.set_json(KV_KEY, &memory)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exec::run_batch;
    use crate::model::Op;
    use redmine_client::ClientOptions;
    use serde_json::json;
    use wiremock::matchers::{body_partial_json, method, path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn issue(id: u32, tracker: u32, epic: &str) -> serde_json::Value {
        json!({
            "id": id, "subject": "x", "project": {"id": 3, "name": "ABC"},
            "tracker": {"id": tracker, "name": "Task"}, "status": {"id": 1, "name": "New"},
            "author": {"id": 7, "name": "Dev"},
            "custom_fields": [
                {"id": 1, "name": "Epic", "value": "E1"},
                {"id": 2, "name": "Epic type", "value": epic}
            ]
        })
    }

    fn sub() -> SubtaskDraft {
        SubtaskDraft {
            key: "k1".into(),
            parent_id: 1,
            parent_subject: String::new(),
            project_id: 3,
            project_name: String::new(),
            tracker_id: 4,
            subject: "Sửa lỗi".into(),
            start_date: None,
            custom_fields: vec![],
        }
    }

    #[test]
    fn refusal_matches_the_longest_field_name_in_any_language() {
        let known = [(1, "Epic"), (2, "Epic type"), (3, "Team")];
        assert_eq!(
            named_in("Redmine từ chối dữ liệu: Epic type cannot be blank", &known),
            vec![2]
        );
        // Seen on a real server: the message does not keep the name's case.
        assert_eq!(
            named_in("Epic type cannot be blank", &[(1, "Epic Type")]),
            vec![1]
        );
        assert_eq!(
            named_in("Epic không thể để trống; Team is invalid", &known),
            vec![1, 3]
        );
        assert!(named_in("Teams is invalid", &known).is_empty());
    }

    #[test]
    fn parent_value_is_suggested_before_siblings_and_memory() {
        let sample = |id: u32, parent: Option<u32>, epic: &str| -> Issue {
            let mut v = issue(id, 4, epic);
            v["parent"] = json!(parent.map(|p| json!({ "id": p })));
            serde_json::from_value(v).unwrap()
        };
        let field = |value: &str| CustomField {
            id: 2,
            name: "Epic type".into(),
            value: json!(value),
        };
        let remembered = [field("Remembered")];
        let refused = vec![(2, json!("Retired"))];
        let suggest = |sub: &SubtaskDraft, parent: &str, sibling: &str| {
            let samples = [
                sample(1, None, parent),
                sample(11, Some(1), sibling),
                sample(20, Some(9), "Other"),
            ];
            choices(sub, &[], &remembered, &[], &samples.each_ref(), &refused)[0]
                .value
                .clone()
        };
        assert_eq!(suggest(&sub(), "Parent", "Sibling"), Some(json!("Parent")));
        assert_eq!(suggest(&sub(), "", "Sibling"), Some(json!("Sibling")));
        assert_eq!(suggest(&sub(), "", ""), Some(json!("Remembered")));
        // A value Redmine refused is not suggested, wherever it comes from.
        assert_eq!(
            suggest(&sub(), "Retired", "Sibling"),
            Some(json!("Sibling"))
        );
        let mut retired = sub();
        retired.custom_fields = vec![field("Retired")];
        assert_eq!(suggest(&retired, "Parent", ""), Some(json!("Parent")));
        // What the user already chose stays.
        let mut chosen = sub();
        chosen.custom_fields = vec![field("Chosen")];
        assert_eq!(suggest(&chosen, "Parent", "Sibling"), Some(json!("Chosen")));
    }

    #[test]
    fn refused_value_is_remembered_after_the_batch_is_retried() {
        let store = Store::open_in_memory().unwrap();
        let url = "https://redmine.example";
        let mut sent = sub();
        sent.custom_fields = vec![CustomField {
            id: 2,
            name: "Epic Type".into(),
            value: json!("Retired"),
        }];
        let id = store
            .create_batch("t", url, &[OpPayload::CreateSubtask(sent)])
            .unwrap();
        let mut batch = store.list_batches(1).unwrap().remove(0);
        assert_eq!(batch.id, id);
        batch.ops[0].status = OpStatus::Failed;
        // About another field: the value itself was fine.
        batch.ops[0].error = Some(format!(
            "{}Team cannot be blank",
            redmine_client::VALIDATION_PREFIX
        ));
        remember(&store, &batch).unwrap();
        assert!(refused_values(&store, url).unwrap().is_empty());

        batch.ops[0].error = Some(format!(
            "{}Epic type is not included in the list",
            redmine_client::VALIDATION_PREFIX
        ));
        remember(&store, &batch).unwrap();
        assert_eq!(
            refused_values(&store, url).unwrap(),
            vec![(2, json!("Retired"))]
        );
        assert!(
            refused_values(&store, "https://other.example")
                .unwrap()
                .is_empty()
        );
    }

    #[tokio::test]
    async fn refused_subtask_is_created_with_the_chosen_value_which_is_remembered() {
        let server = MockServer::start().await;
        let list = |issues: Vec<serde_json::Value>| {
            ResponseTemplate::new(200).set_body_json(json!({ "issues": issues }))
        };
        Mock::given(method("GET"))
            .and(path("/issues.json"))
            .and(query_param("parent_id", "1"))
            // The other tracker's sibling is not a model for this one.
            .respond_with(list(vec![issue(10, 9, "Other"), issue(11, 4, "")]))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/issues.json"))
            .and(query_param("project_id", "3"))
            .and(query_param("tracker_id", "4"))
            .respond_with(list(vec![
                issue(20, 4, "Bug"),
                issue(21, 4, "Feature"),
                issue(22, 4, "Bug"),
            ]))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/issues/1.json"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({"issue": issue(1, 2, "")})),
            )
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/issues.json"))
            .and(body_partial_json(
                json!({"issue": {"custom_fields": [{"id": 2, "value": "Feature"}]}}),
            ))
            .respond_with(
                ResponseTemplate::new(201).set_body_json(json!({"issue": issue(77, 4, "Feature")})),
            )
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .respond_with(
                ResponseTemplate::new(422)
                    .set_body_json(json!({"errors": ["Epic type cannot be blank"]})),
            )
            .expect(1)
            .mount(&server)
            .await;

        Mock::given(method("GET"))
            .and(path("/issues.json"))
            .and(query_param("cf_2", "*"))
            .respond_with(list(vec![issue(30, 9, "Bug"), issue(31, 9, "Product")]))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/issues.json"))
            .and(query_param("cf_2", "!Bug|Product"))
            .respond_with(list(vec![]))
            .mount(&server)
            .await;

        let store = Store::open_in_memory().unwrap();
        let url = server.uri();
        let client = RedmineClient::new(&url, "k", ClientOptions::default()).unwrap();
        let ask = |error: Option<String>| {
            [FieldRequest {
                subtask: sub(),
                error,
            }]
        };
        // Nothing remembered: nothing to ask.
        let none = subtask_fields(&store, &client, &url, &ask(None))
            .await
            .unwrap();
        assert!(none.is_empty());

        let id = store
            .create_batch("t", &url, &[OpPayload::CreateSubtask(sub())])
            .unwrap();
        let batch = run_batch(&store, &client, id, &url, 7, &mut |_: &Op| {})
            .await
            .unwrap();
        let found = subtask_fields(&store, &client, &url, &ask(batch.ops[0].error.clone()))
            .await
            .unwrap();
        let field = &found[0].fields[0];
        assert_eq!((found[0].fields.len(), field.id), (1, 2));
        assert_eq!(field.value, Some(json!("Bug")));
        let seen: Vec<_> = field
            .options
            .iter()
            .map(|o| (&o.value, o.issue_id))
            .collect();
        assert_eq!(
            seen,
            vec![
                (&json!("Bug"), Some(20)),
                (&json!("Feature"), Some(21)),
                (&json!("Product"), Some(31))
            ]
        );

        // The refusal alone is enough for the next write to ask up front.
        let next = subtask_fields(&store, &client, &url, &ask(None))
            .await
            .unwrap();
        assert_eq!(next, found);

        let chosen = CustomField {
            id: 2,
            name: "Epic type".into(),
            value: json!("Feature"),
        };
        store
            .set_subtask_fields(id, &HashMap::from([("k1".to_string(), vec![chosen])]))
            .unwrap();
        store.reset_failed(id).unwrap();
        let batch = run_batch(&store, &client, id, &url, 7, &mut |_: &Op| {})
            .await
            .unwrap();
        assert_eq!(batch.ops[0].result_id, Some(77));

        remember(&store, &batch).unwrap();
        // Another project with this tracker is asked too, from its own issues.
        let memory: Memory = store.get_json(KV_KEY).unwrap().unwrap();
        let mut other = sub();
        other.project_id = 99;
        assert_eq!(accepted_elsewhere(&memory, &url, &other), vec![2]);
        other.tracker_id = 5;
        assert!(accepted_elsewhere(&memory, &url, &other).is_empty());

        let next = subtask_fields(&store, &client, &url, &ask(None))
            .await
            .unwrap();
        assert_eq!(next[0].fields[0].value, Some(json!("Feature")));
    }
}
