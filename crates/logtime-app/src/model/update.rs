//! New versions of the app: looked for in the background, installed when the user asks.

use std::time::Duration;

use chrono::{DateTime, Local};
use gpui_kit::*;
use logtime_service::update::Release;

use crate::model::kept::Kept;
use crate::{leaving, model, runtime};

const LOOK_EVERY: Duration = Duration::from_secs(6 * 60 * 60);

#[derive(Default)]
pub struct Updates {
    /// The newer version that is out.
    pub found: Option<Release>,
    pub checking: bool,
    pub checked: Option<DateTime<Local>>,
    /// Why the last look failed.
    pub error: Option<SharedString>,
    /// The share downloaded, while a version is being installed.
    pub installing: Option<f32>,
    pub install_error: Option<SharedString>,
    /// The version the user was told about.
    announced: Option<String>,
}

/// Looks now and every six hours, until the app quits.
pub fn start(cx: &mut App) {
    let updates = cx.global::<Kept>().updates.clone();
    updates.update(cx, |updates, cx| {
        updates.check(cx);
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(LOOK_EVERY).await;
                if this.update(cx, |this, cx| this.check(cx)).is_err() {
                    return;
                }
            }
        })
        .detach();
    });
}

impl Updates {
    /// The new version's number, the first time it is asked for: it is announced once.
    pub fn announce(&mut self) -> Option<String> {
        let version = self.found.as_ref().map(|r| r.version.clone());
        let new = version.filter(|v| self.announced.as_ref() != Some(v))?;
        self.announced = Some(new.clone());
        Some(new)
    }

    /// This app can put the new version in its own place.
    pub fn installable(&self) -> bool {
        self.found.as_ref().is_some_and(|r| r.download.is_some())
    }

    pub fn check(&mut self, cx: &mut Context<Self>) {
        if self.checking || self.installing.is_some() {
            return;
        }
        self.checking = true;
        self.error = None;
        cx.notify();
        let service = model::service(cx);
        cx.spawn(async move |this, cx| {
            let answer = runtime::run(async move { service.new_version().await }).await;
            let _ = this.update(cx, |this, cx| {
                this.checking = false;
                this.checked = Some(Local::now());
                match answer {
                    Ok(found) => this.found = found,
                    // What was found before is still out.
                    Err(failure) => this.error = Some(failure.message.into()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Downloads, installs and restarts. On failure `install_error` says what to do.
    pub fn install(&mut self, cx: &mut Context<Self>) {
        let Some(release) = self.found.clone().filter(|_| self.installing.is_none()) else {
            return;
        };
        self.install_error = leaving::why_no_restart(cx).map(Into::into);
        cx.notify();
        if self.install_error.is_some() {
            return;
        }
        self.installing = Some(0.);
        let service = model::service(cx);
        let (progress, mut shares) = tokio::sync::mpsc::unbounded_channel();
        cx.spawn(async move |this, cx| {
            while let Some(share) = shares.recv().await {
                let _ = this.update(cx, |this, cx| {
                    this.installing = this.installing.map(|_| share);
                    cx.notify();
                });
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            let answer = runtime::run(async move {
                let report = move |share: f32| {
                    let _ = progress.send(share);
                };
                service.install_version(&release, report).await
            })
            .await;
            let _ = this.update(cx, |this, cx| {
                this.installing = None;
                match answer {
                    Ok(()) => match leaving::why_no_restart(cx) {
                        None => leaving::restart(cx),
                        // Something started meanwhile: the new version is there for next time.
                        Some(_) => {
                            let said = "Đã cài bản mới. Thoát rồi mở lại app để dùng.";
                            this.install_error = Some(said.into());
                        }
                    },
                    Err(failure) => this.install_error = Some(failure.message.into()),
                }
                cx.notify();
            });
        })
        .detach();
    }
}
