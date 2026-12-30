//! Custom fields Redmine requires on new sub-tasks, and the values picked for them.

use std::collections::HashMap;

use logtime_engine::fields::{FieldChoice, FieldRequest, SubtaskFields};
use redmine_client::CustomField;
use serde_json::Value;

use super::FieldValues;

/// What the new sub-tasks need. Picks are kept by sub-task, parent and field: another parent brings
/// its own suggestion.
#[derive(Default)]
pub struct Fields {
    requests: Vec<FieldRequest>,
    rows: Vec<SubtaskFields>,
    /// Sub-task → parent when `rows` were looked up.
    looked_up: HashMap<String, u32>,
    picked: HashMap<(String, u32, u32), Value>,
}

/// "Backend" or "Backend, Mobile".
pub fn show_value(value: &Value) -> String {
    match value {
        Value::Array(list) => list.iter().map(show_value).collect::<Vec<_>>().join(", "),
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

impl Fields {
    /// True when what is asked for changed, so it has to be looked up again.
    pub fn ask(&mut self, requests: Vec<FieldRequest>) -> bool {
        let changed = self.requests != requests;
        self.requests = requests;
        changed
    }

    fn parent(&self, key: &str) -> Option<u32> {
        let mut asked = self.requests.iter().map(|r| &r.subtask);
        asked.find(|s| s.key == key).map(|s| s.parent_id)
    }

    /// The user's pick, unless it is no longer offered because Redmine refused it.
    fn pick_of(&self, key: &str, field: &FieldChoice) -> Option<Value> {
        let picked = self
            .picked
            .get(&(key.to_string(), self.parent(key)?, field.id))?;
        let offered = field.options.is_empty() || field.options.iter().any(|o| o.value == *picked);
        offered.then(|| picked.clone())
    }

    /// With nothing to suggest, one pick fills the parent's other sub-tasks.
    fn sibling(&self, key: &str, field: u32) -> Option<Value> {
        let parent = self.parent(key);
        let keys = self.requests.iter().map(|r| &r.subtask);
        keys.filter(|s| Some(s.parent_id) == parent).find_map(|s| {
            let same = self.of(&s.key).iter().find(|f| f.id == field)?;
            self.pick_of(&s.key, same)
                .filter(|value| !show_value(value).is_empty())
        })
    }

    pub fn requests(&self) -> &[FieldRequest] {
        &self.requests
    }

    /// What Redmine answered to `asked`.
    pub fn found(&mut self, asked: &[FieldRequest], rows: Vec<SubtaskFields>) {
        let parents = asked.iter().map(|r| &r.subtask);
        self.looked_up = parents.map(|s| (s.key.clone(), s.parent_id)).collect();
        self.rows = rows;
    }

    pub fn pick(&mut self, key: &str, field: u32, value: Value) {
        if let Some(parent) = self.parent(key) {
            self.picked.insert((key.to_string(), parent, field), value);
        }
    }

    /// The fields of a sub-task, while its parent is the one they were looked up for.
    pub fn of(&self, key: &str) -> &[FieldChoice] {
        let same =
            self.parent(key).is_some() && self.parent(key) == self.looked_up.get(key).copied();
        let row = self.rows.iter().find(|r| r.key == key && same);
        row.map_or(&[], |r| &r.fields)
    }

    /// The value of each field: picked, else suggested, else what a sibling was given.
    pub fn values(&self) -> FieldValues {
        let keys = self.requests.iter().map(|r| &r.subtask.key);
        let with_fields = keys.filter(|key| !self.of(key).is_empty());
        with_fields
            .map(|key| {
                let values = self.of(key).iter().map(|field| CustomField {
                    id: field.id,
                    name: field.name.clone(),
                    value: self
                        .pick_of(key, field)
                        .or_else(|| field.value.clone())
                        .or_else(|| self.sibling(key, field.id))
                        .unwrap_or_else(|| Value::String(String::new())),
                });
                (key.clone(), values.collect())
            })
            .collect()
    }

    /// Some field still has no value.
    pub fn missing(&self) -> bool {
        self.values().values().flatten().any(|v| v.is_blank())
    }
}

#[cfg(test)]
mod tests {
    use logtime_engine::fields::FieldOption;
    use logtime_engine::model::SubtaskDraft;
    use serde_json::json;

    use super::*;

    fn request(key: &str, parent: u32) -> FieldRequest {
        FieldRequest {
            subtask: SubtaskDraft {
                key: key.into(),
                parent_id: parent,
                parent_subject: String::new(),
                project_id: 1,
                project_name: String::new(),
                tracker_id: 2,
                subject: String::new(),
                start_date: None,
                custom_fields: Vec::new(),
            },
            error: None,
        }
    }

    fn row(key: &str, suggested: Option<&str>) -> SubtaskFields {
        let option = |v: &str| FieldOption {
            value: json!(v),
            issue_id: None,
        };
        SubtaskFields {
            key: key.into(),
            fields: vec![FieldChoice {
                id: 4,
                name: "Epic type".into(),
                value: suggested.map(|v| json!(v)),
                options: vec![option("Backend"), option("Frontend")],
            }],
        }
    }

    fn shown(fields: &Fields, key: &str) -> String {
        show_value(&fields.values()[key][0].value)
    }

    #[test]
    fn a_pick_beats_the_suggestion_of_its_parent() {
        let asked = vec![request("a", 1), request("b", 1), request("c", 2)];
        let mut fields = Fields::default();
        assert!(fields.ask(asked.clone()));
        assert!(!fields.ask(asked.clone()), "nothing new to look up");
        fields.found(
            &asked,
            vec![row("a", None), row("b", None), row("c", Some("Frontend"))],
        );
        assert!(fields.missing());
        assert_eq!(shown(&fields, "c"), "Frontend");

        fields.pick("a", 4, json!("Backend"));
        assert_eq!(shown(&fields, "a"), "Backend");
        assert_eq!(shown(&fields, "b"), "Backend", "its sibling too");
        assert_eq!(shown(&fields, "c"), "Frontend");
        assert!(!fields.missing());

        // Another parent: its fields are looked up again, the others stay.
        let moved = vec![request("a", 1), request("b", 1), request("c", 1)];
        assert!(fields.ask(moved));
        assert!(fields.of("c").is_empty());
        assert_eq!(fields.of("a").len(), 1);

        // Redmine refused the value, so it is not offered again and the pick does not count.
        let mut refused = row("a", None);
        refused.fields[0].options.remove(0);
        fields.found(&asked, vec![refused]);
        assert!(fields.missing());
        assert_eq!(show_value(&json!(["Backend", "Mobile"])), "Backend, Mobile");
    }
}
