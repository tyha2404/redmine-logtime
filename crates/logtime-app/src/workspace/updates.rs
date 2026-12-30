//! A new version on screen: a notice once, then marks in the activity bar and the status bar.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{Icon, Sizable as _, WindowExt as _};
use gpui_kit::*;
use logtime_service::settings::Group;

use super::{Page, Workspace};
use crate::update_dialog;

/// The notice, of which there is one at a time.
struct NewVersion;

impl Workspace {
    fn new_version(&self, cx: &App) -> Option<String> {
        let found = self.updates.read(cx).found.as_ref();
        found.map(|release| release.version.clone())
    }

    /// Says once that a new version is out.
    pub(super) fn announce_update(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(version) = self.updates.update(cx, |u, _| u.announce()) else {
            return;
        };
        let workspace = cx.entity().downgrade();
        let notice = Notification::new()
            .id::<NewVersion>()
            .message(format!("Có bản mới {version}."))
            .action(move |_, _, cx| {
                let workspace = workspace.clone();
                Button::new("update-toast")
                    .label("Xem")
                    .on_click(cx.listener(move |notice, _, window, cx| {
                        notice.dismiss(window, cx);
                        let workspace = workspace.clone();
                        window.defer(cx, move |window, cx| {
                            let _ = workspace.update(cx, |this, cx| this.offer_update(window, cx));
                        });
                    }))
            });
        window.push_notification(notice, cx);
    }

    /// The update dialog when this app can install the version; the install command otherwise.
    fn offer_update(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.remove_notification::<NewVersion>(cx);
        if self.updates.read(cx).installable() {
            update_dialog::open(window, cx);
        } else {
            self.asked_day = None;
            self.open(Page::Settings, Some(Group::App), cx);
        }
    }

    pub(super) fn update_button(&self, cx: &mut Context<Self>) -> Option<Button> {
        let version = self.new_version(cx)?;
        let how = match self.updates.read(cx).installable() {
            true => "bấm để cập nhật",
            false => "xem cách cập nhật",
        };
        let label = format!("Có bản {version}, {how}");
        let icon = Icon::default().path("codicons/cloud-download.svg");
        let button = Button::new("nav-update")
            .icon(icon)
            .ghost()
            .accessibility_label(label.clone())
            .tooltip(label);
        Some(button.on_click(cx.listener(|this, _, window, cx| this.offer_update(window, cx))))
    }

    pub(super) fn update_status(&self, cx: &mut Context<Self>) -> Option<Button> {
        let version = self.new_version(cx)?;
        let button = Button::new("status-update")
            .link()
            .xsmall()
            .label(format!("Có bản {version}"));
        Some(button.on_click(cx.listener(|this, _, window, cx| this.offer_update(window, cx))))
    }
}
