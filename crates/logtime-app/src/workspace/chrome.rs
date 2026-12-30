//! What stays on screen around every page: the activity bar and the status bar.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Icon, Selectable as _, h_flex, v_flex};
use gpui_kit::*;

use super::{Page, Workspace};
use crate::{APP_VERSION, fmt, menus, model};

/// Daily work at the top, settings at the foot.
const NAV: [(Page, &str, &str, &str); 5] = [
    (
        Page::Calendar,
        "nav-calendar",
        "Lịch tháng",
        "codicons/calendar.svg",
    ),
    (
        Page::Report,
        "nav-report",
        "Ghi logtime",
        "codicons/checklist.svg",
    ),
    (Page::Leave, "nav-leave", "Ngày nghỉ", "codicons/coffee.svg"),
    (
        Page::History,
        "nav-history",
        "Lịch sử ghi",
        "codicons/history.svg",
    ),
    (
        Page::Settings,
        "nav-settings",
        "Cài đặt",
        "codicons/settings-gear.svg",
    ),
];

impl Workspace {
    fn nav_button(&self, index: usize, cx: &mut Context<Self>) -> Button {
        let (page, id, label, icon) = NAV[index];
        let mut icon = Icon::default().path(icon);
        // Gold marks the page one is on, as in the old app.
        if self.page == page {
            icon = icon.text_color(cx.theme().primary);
        }
        Button::new(id)
            .icon(icon)
            .ghost()
            .accessibility_label(label)
            .tooltip(menus::tip(label, &*page.action()))
            .selected(self.page == page)
            .toggled(self.page == page)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.asked_day = None;
                this.go(page, cx);
            }))
    }

    pub(super) fn activity_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let me = self.session.read(cx).me.clone();
        let host = fmt::host(&model::service(cx).settings().redmine_url);
        let daily: Vec<Button> = (0..4).map(|index| self.nav_button(index, cx)).collect();
        let settings = self.nav_button(4, cx);
        let update = self.update_button(cx);
        let theme = cx.theme();
        let avatar = me.map(|name| {
            let initials = fmt::initials(&name);
            div()
                .id("me")
                .test_support()
                .aria_label(format!("{initials}, {name} trên {host}"))
                .size(px(28.))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(theme.muted)
                .text_xs()
                .child(initials)
        });
        v_flex()
            .flex_shrink_0()
            .items_center()
            .justify_between()
            .p_1()
            .bg(theme.sidebar)
            .child(v_flex().gap_1().children(daily))
            .child(
                v_flex()
                    .gap_1()
                    .items_center()
                    .children(update)
                    .children(avatar)
                    .child(settings),
            )
    }

    pub(super) fn status_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let host = fmt::host(&model::service(cx).settings().redmine_url);
        let version = format!("Logtime {APP_VERSION}");
        let update = self.update_status(cx);
        let theme = cx.theme();
        h_flex()
            .flex_shrink_0()
            .justify_between()
            .gap_2()
            .px_3()
            .py_1()
            .bg(theme.sidebar)
            .border_t_1()
            .border_color(theme.border)
            .text_xs()
            .text_color(theme.muted_foreground)
            .child(
                div()
                    .id("status-host")
                    .test_support()
                    .aria_label(host.clone())
                    .min_w_0()
                    .truncate()
                    .child(host),
            )
            .child(
                h_flex().flex_shrink_0().gap_3().children(update).child(
                    div()
                        .id("status-version")
                        .test_support()
                        .aria_label(version.clone())
                        .child(version),
                ),
            )
    }
}
