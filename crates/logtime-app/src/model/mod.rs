//! State that lives as long as the app, not the window.

pub mod batches;
pub mod calendar;
pub mod kept;
pub mod leave;
pub mod quit;
pub mod recheck;
pub mod reminder;
pub mod report;
mod report_write;
pub mod session;
pub mod update;

use std::sync::Arc;

use gpui_kit::{App, Global};
use logtime_service::Service;
use logtime_service::model::Batch;

/// The one service of the running app.
pub struct Services(pub Arc<Service>);

impl Global for Services {}

pub fn install(service: Arc<Service>, cx: &mut App) {
    cx.set_global(Services(service));
    cx.set_global(SettingsSaved);
    cx.set_global(Written::default());
    let kept = kept::Kept::new(cx);
    cx.set_global(kept);
}

pub fn service(cx: &App) -> Arc<Service> {
    cx.global::<Services>().0.clone()
}

/// Told whenever the settings were saved, wherever that happened.
pub struct SettingsSaved;

impl Global for SettingsSaved {}

/// Tells every observer that the settings are different now.
pub fn settings_saved(cx: &mut App) {
    cx.set_global(SettingsSaved);
}

/// Told whenever something reached Redmine: what is on screen may be out of date.
/// Holds the batch written, when that is what happened.
#[derive(Default)]
pub struct Written(pub Option<Batch>);

impl Global for Written {}

pub fn written(batch: Batch, cx: &mut App) {
    cx.set_global(Written(Some(batch)));
}
