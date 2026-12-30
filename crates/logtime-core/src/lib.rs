//! Domain logic that does not touch the network: settings, calendar
//! summaries, leave, recurring work and the hour planner.

pub mod calendar;
pub mod find;
pub mod leave;
pub mod missing;
pub mod planner;
pub mod recurring;
pub mod reminder;
mod settings;
pub mod version;

pub use settings::{AiAgent, LeaveType, RecurringTask, Settings, default_allowance};
