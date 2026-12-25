use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct IdName {
    pub id: u32,
    #[serde(default)]
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct IdRef {
    pub id: u32,
    /// Not sent by Redmine on time entries; the app fills it in for display.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    /// The issue's parent task, also filled in by the app for display.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<Box<IdRef>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct User {
    pub id: u32,
    pub login: String,
    #[serde(default)]
    pub firstname: String,
    #[serde(default)]
    pub lastname: String,
}

impl User {
    pub fn display_name(&self) -> String {
        format!("{} {}", self.firstname, self.lastname)
            .trim()
            .to_string()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TimeEntry {
    pub id: u32,
    pub project: IdName,
    pub issue: Option<IdRef>,
    pub user: IdName,
    pub activity: IdName,
    pub hours: f64,
    #[serde(default)]
    pub comments: Option<String>,
    pub spent_on: NaiveDate,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Activity {
    pub id: u32,
    pub name: String,
    #[serde(default)]
    pub is_default: bool,
    #[serde(default = "default_true")]
    pub active: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Tracker {
    pub id: u32,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Issue {
    pub id: u32,
    pub project: IdName,
    pub tracker: IdName,
    pub status: IdName,
    pub subject: String,
    #[serde(default)]
    pub parent: Option<IdRef>,
    pub author: IdName,
    #[serde(default)]
    pub assigned_to: Option<IdName>,
    #[serde(default, skip_serializing)]
    pub custom_fields: Vec<CustomField>,
}

/// A custom field's value on an issue. `value` is a string, or a list of
/// strings when the field takes several.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CustomField {
    pub id: u32,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub value: serde_json::Value,
}

impl CustomField {
    pub fn is_blank(&self) -> bool {
        match &self.value {
            serde_json::Value::Null => true,
            serde_json::Value::String(s) => s.trim().is_empty(),
            serde_json::Value::Array(a) => a.is_empty(),
            _ => false,
        }
    }

    /// Its non-blank values as text, one or several.
    pub fn texts(&self) -> Vec<&str> {
        let one = |v: &'_ serde_json::Value| v.as_str().is_some_and(|s| !s.trim().is_empty());
        match &self.value {
            serde_json::Value::Array(a) => a
                .iter()
                .filter(|v| one(v))
                .filter_map(|v| v.as_str())
                .collect(),
            v if one(v) => v.as_str().into_iter().collect(),
            _ => Vec::new(),
        }
    }
}

/// Body for `POST /issues.json`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NewIssue {
    pub project_id: u32,
    pub tracker_id: u32,
    pub subject: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_issue_id: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub assigned_to_id: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_date: Option<NaiveDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due_date: Option<NaiveDate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub custom_fields: Vec<CustomField>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Project {
    pub id: u32,
    pub name: String,
    #[serde(default)]
    pub identifier: String,
    #[serde(default)]
    pub parent: Option<IdName>,
}

/// Body for `POST /time_entries.json`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NewTimeEntry {
    pub issue_id: u32,
    pub spent_on: NaiveDate,
    pub hours: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub activity_id: Option<u32>,
    pub comments: String,
}

/// `GET /custom_fields.json`, admins only.
#[derive(Debug, Deserialize)]
pub(crate) struct CustomFieldsEnvelope {
    pub custom_fields: Vec<CustomFieldDef>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct CustomFieldDef {
    pub id: u32,
    #[serde(default)]
    pub possible_values: Vec<PossibleValue>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct PossibleValue {
    pub value: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct UserEnvelope {
    pub user: User,
}

#[derive(Debug, Deserialize)]
pub(crate) struct TimeEntriesPage {
    pub time_entries: Vec<TimeEntry>,
    pub total_count: u32,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ActivitiesEnvelope {
    pub time_entry_activities: Vec<Activity>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ErrorsEnvelope {
    pub errors: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct TrackersEnvelope {
    pub trackers: Vec<Tracker>,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct IssueEnvelope<T> {
    pub issue: T,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct TimeEntryEnvelope<T> {
    pub time_entry: T,
}

#[derive(Debug, Deserialize)]
pub(crate) struct IssuesPage {
    pub issues: Vec<Issue>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ProjectsPage {
    pub projects: Vec<Project>,
    #[serde(default)]
    pub total_count: u32,
}
