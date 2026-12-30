//! The report's draft and the agent's run. They outlive the page, so leaving it loses nothing.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use chrono::NaiveDate;
use gpui_kit::*;
use logtime_service::draft::{Context as WriteContext, Draft, FieldValues};
use logtime_service::model::{SubtaskDraft, WritePlan};
use logtime_service::{Failure, FieldRequest, IssueBrief, Progress};
use redmine_client::Activity;

use super::recheck::Freshness;
use crate::field_form::FieldForm;
use crate::{model, runtime};

/// The agent or the quick match at work.
pub struct Run {
    pub what: &'static str,
    pub since: Instant,
    _tick: Task<()>,
}

impl Run {
    /// Starts counting; `cx` is shown again every second.
    pub fn start<T: 'static>(what: &'static str, cx: &mut Context<T>) -> Self {
        let tick = cx.spawn(async move |shown, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                if shown.update(cx, |_, cx| cx.notify()).is_err() {
                    return;
                }
            }
        });
        Self {
            what,
            since: Instant::now(),
            _tick: tick,
        }
    }
}

pub struct Report {
    /// The calendar day this report is for; None on the report page, which takes several.
    pub day: Option<NaiveDate>,
    pub draft: Draft,
    pub run: Option<Run>,
    /// Its progress lines.
    pub log: Vec<SharedString>,
    pub error: Option<SharedString>,
    /// What the last write put on Redmine.
    pub done: Option<SharedString>,
    /// Looking up what the write needs.
    pub preparing: bool,
    pub fresh: Freshness,
    /// Tracker the profile found, when Settings names none.
    profile_tracker: Option<u32>,
    pub has_profile: bool,
    /// Custom fields of the new sub-tasks, by task key.
    pub fields: Entity<FieldForm>,
    /// Activities work can use.
    pub activities: Vec<Activity>,
    /// Sub-tasks of the chosen parents; None while they are read.
    children: HashMap<u32, Option<Vec<IssueBrief>>>,
    _subs: Vec<Subscription>,
}

/// The plan to confirm is ready.
pub struct Confirm(pub WritePlan);

impl EventEmitter<Confirm> for Report {}

impl Report {
    pub fn new(day: Option<NaiveDate>, cx: &mut Context<Self>) -> Self {
        let service = model::service(cx);
        let mut draft = Draft::default();
        // What was last typed and analysed, from before the app was closed.
        if let Ok(last) = service.last_report(day) {
            draft.adopt(last.view);
            draft.text = last.text;
        }
        let fields = cx.new(|_| FieldForm::default());
        let subs = vec![
            cx.observe(&fields, |_, _, cx| cx.notify()),
            // What was refused may get through from the history.
            cx.observe_global::<model::Written>(|report, cx| {
                let batch = cx.global::<model::Written>().0.clone();
                if let Some(batch) = batch.filter(|b| report.draft.waits_for(b)) {
                    report.after_write(&batch, cx);
                }
                report.recheck(cx);
            }),
        ];
        let mut report = Self {
            day,
            draft,
            run: None,
            log: Vec::new(),
            error: None,
            done: None,
            preparing: false,
            fresh: Freshness::default(),
            profile_tracker: None,
            has_profile: false,
            fields,
            activities: Vec::new(),
            children: HashMap::new(),
            _subs: subs,
        };
        report.refresh(cx);
        report
    }

    pub fn running(&self) -> bool {
        self.run.is_some()
    }

    /// Reads again what comes from the settings and the profile.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        let service = model::service(cx);
        let profile = service.profile().ok().flatten();
        self.has_profile = profile.is_some();
        self.profile_tracker = profile.and_then(|p| p.subtask_tracker_id);
        if service.is_configured() {
            cx.spawn(async move |report, cx| {
                // Without them the picker offers the default only.
                let answer = runtime::run(async move { service.work_activities().await }).await;
                let _ = report.update(cx, |report, cx| {
                    report.activities = answer.unwrap_or_default();
                    cx.notify();
                });
            })
            .detach();
        }
        self.changed(cx);
    }

    fn tracker(&self, settings: &logtime_core::Settings) -> Option<u32> {
        settings.subtask_tracker_id.or(self.profile_tracker)
    }

    pub(super) fn context<'a>(
        &self,
        settings: &'a logtime_core::Settings,
        values: &'a FieldValues,
    ) -> WriteContext<'a> {
        WriteContext {
            settings,
            tracker_id: self.tracker(settings),
            values,
        }
    }

    /// Why nothing can be written, when that is so.
    pub fn blocker(&self, cx: &App) -> Option<String> {
        let settings = model::service(cx).settings();
        let values = self.fields.read(cx).values();
        self.draft.blocker(&self.context(&settings, &values))
    }

    /// Changes the draft, then looks up what the change needs.
    pub fn edit(&mut self, change: impl FnOnce(&mut Draft), cx: &mut Context<Self>) {
        change(&mut self.draft);
        self.changed(cx);
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        let requests = self.field_requests(cx);
        self.fields.update(cx, |form, cx| form.ask(requests, cx));
        self.read_children(cx);
        cx.notify();
    }

    /// The new sub-tasks still to write. Keyed by task: a sub-task's own key changes with its name.
    fn field_requests(&self, cx: &App) -> Vec<FieldRequest> {
        let Some(tracker_id) = self.tracker(&model::service(cx).settings()) else {
            return Vec::new();
        };
        let tasks = self.draft.view().into_iter().flat_map(|v| &v.tasks);
        tasks
            .filter_map(|t| {
                let key = &t.task.key;
                let choice = self.draft.choice(key)?;
                let parent = choice.parent.as_ref()?;
                let left = self.draft.rows(key).iter().any(|r| !r.written);
                if choice.subtask.is_some() || !left {
                    return None;
                }
                let subtask = SubtaskDraft {
                    key: key.clone(),
                    parent_id: parent.id,
                    parent_subject: String::new(),
                    project_id: parent.project_id,
                    project_name: String::new(),
                    tracker_id,
                    subject: String::new(),
                    start_date: None,
                    custom_fields: Vec::new(),
                };
                Some(FieldRequest {
                    subtask,
                    error: None,
                })
            })
            .collect()
    }

    /// Sub-tasks of every chosen parent, read once each.
    fn read_children(&mut self, cx: &mut Context<Self>) {
        let tasks = self.draft.view().into_iter().flat_map(|v| &v.tasks);
        let parents: Vec<u32> = tasks
            .filter_map(|t| Some(self.draft.choice(&t.task.key)?.parent.as_ref()?.id))
            .collect();
        for parent in parents {
            if self.children.contains_key(&parent) {
                continue;
            }
            self.children.insert(parent, None);
            let service = model::service(cx);
            cx.spawn(async move |report, cx| {
                let answer = runtime::run(async move { service.children(parent).await }).await;
                let _ = report.update(cx, |report, cx| {
                    match answer {
                        Ok(list) => report.children.insert(parent, Some(list)),
                        // Asked again on the next change.
                        Err(_) => report.children.remove(&parent),
                    };
                    cx.notify();
                });
            })
            .detach();
        }
    }

    /// The sub-tasks task `key` can be logged on: the parent's, and the one the agent found.
    pub fn subtasks(&self, key: &str) -> Vec<IssueBrief> {
        let parent = self.draft.choice(key).and_then(|c| c.parent.as_ref());
        let Some(parent) = parent.map(|p| p.id) else {
            return Vec::new();
        };
        let known = self.children.get(&parent).cloned().flatten();
        let mut list = known.unwrap_or_default();
        let found = self
            .draft
            .task(key)
            .and_then(|t| t.existing_subtask.clone());
        if let Some(found) = found.filter(|f| f.parent_id == Some(parent))
            && !list.iter().any(|i| i.id == found.id)
        {
            list.insert(0, found);
        }
        list
    }

    /// Parents in this report, chosen or found by the agent: first in every parent picker.
    pub fn parents(&self) -> Vec<IssueBrief> {
        let tasks = || self.draft.view().into_iter().flat_map(|v| &v.tasks);
        let chosen = tasks().filter_map(|t| self.draft.choice(&t.task.key)?.parent.clone());
        let found = tasks().filter_map(|t| t.parent.clone());
        let mut parents: Vec<IssueBrief> = Vec::new();
        for parent in chosen.chain(found) {
            if !parents.iter().any(|p| p.id == parent.id) {
                parents.push(parent);
            }
        }
        parents
    }

    /// Analyses the text with the agent, or matches it against past work.
    pub fn analyze(&mut self, quick: bool, cx: &mut Context<Self>) {
        if self.running() || self.draft.text.trim().is_empty() {
            return;
        }
        let what = match quick {
            true => "Đang khớp với việc đã ghi trước đây",
            false => "AI đang làm việc",
        };
        self.run = Some(Run::start(what, cx));
        self.fresh.reset();
        self.preparing = false;
        self.error = None;
        self.done = None;
        self.log.clear();
        cx.notify();
        let service = model::service(cx);
        let (text, day) = (self.draft.text.clone(), self.day);
        let (progress, mut lines) = tokio::sync::mpsc::unbounded_channel::<String>();
        cx.spawn(async move |report, cx| {
            while let Some(line) = lines.recv().await {
                let _ = report.update(cx, |report, cx| {
                    report.log.push(line.into());
                    cx.notify();
                });
            }
        })
        .detach();
        cx.spawn(async move |report, cx| {
            let answer = runtime::run(async move {
                if quick {
                    service.quick_report(text, day).await
                } else {
                    let mut on_progress = |p: Progress| {
                        let _ = progress.send(p.text);
                    };
                    service.analyze_report(text, day, &mut on_progress).await
                }
            })
            .await;
            let _ = report.update(cx, |report, cx| {
                report.run = None;
                match answer {
                    Ok(view) => {
                        report.edit(|draft| draft.adopt(Some(view)), cx);
                    }
                    Err(failure) => report.fail(failure, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn fail(&mut self, failure: Failure, cx: &mut Context<Self>) {
        self.error = Some(failure.message.into());
        cx.notify();
    }

    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        model::service(cx).cancel_ai();
    }

    /// Drops the analysis; the text stays.
    pub fn discard(&mut self, cx: &mut Context<Self>) {
        self.edit(|draft| draft.adopt(None), cx);
        self.fresh.reset();
        self.preparing = false;
        self.error = None;
        if let Err(failure) = model::service(cx).clear_last_report(self.day) {
            self.fail(failure, cx);
        }
        cx.notify();
    }

    /// Another Redmine: nothing typed or chosen here applies there.
    pub fn forget(&mut self, cx: &mut Context<Self>) {
        self.discard(cx);
        self.draft.text.clear();
        self.done = None;
        self.children.clear();
        self.refresh(cx);
    }
}
