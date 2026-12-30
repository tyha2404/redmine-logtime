mod after;
mod blockers;
mod choices;
mod day;
mod entry;
mod fields;
mod phase;
mod plan;
mod recheck;
mod rows;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::NaiveDate;
use logtime_core::Settings;
use redmine_client::CustomField;

pub use after::Written;
pub use choices::Choice;
pub(crate) use choices::new_key;
pub use day::{DayState, DayView, hours_text, parse_hours};
pub use entry::{Entry, recurring_plan};
pub use fields::{Fields, show_value};
pub use phase::Phase;
pub use plan::subject_of;
pub use rows::{LeaveRow, RecurringRow, Row};

use crate::ReportView;

/// Custom field values picked for new sub-tasks, by task key.
pub type FieldValues = BTreeMap<String, Vec<CustomField>>;

const EPS: f64 = 1e-6;

/// What the settings, Redmine's required fields and the profile say about this write.
pub struct Context<'a> {
    pub settings: &'a Settings,
    /// Tracker of the sub-tasks to create.
    pub tracker_id: Option<u32>,
    pub values: &'a FieldValues,
}

/// A report and everything the user decided about it.
#[derive(Default)]
pub struct Draft {
    pub text: String,
    view: Option<ReportView>,
    choices: HashMap<String, Choice>,
    /// Hours the user typed, by item id; the planner's split otherwise.
    edits: HashMap<String, f64>,
    /// Unticked entries, by item id.
    off: HashSet<String>,
    /// Hours written to Redmine from this analysis, by item id.
    written: HashMap<String, f64>,
    /// Redmine's ids of those entries.
    entries: HashSet<u32>,
    /// Entries Redmine refused, by item id: writing them again replaces these ops.
    refused: HashMap<String, i64>,
}

fn item_id(task: &str, date: NaiveDate) -> String {
    format!("{task}|{date}")
}

pub fn leave_id(date: NaiveDate) -> String {
    format!("leave|{date}")
}

fn recurring_id(id: &str, date: NaiveDate) -> String {
    format!("rec|{id}|{date}")
}
