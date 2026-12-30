//! One logtime already on Redmine: where the task sits, what it is and how long.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::*;
use redmine_client::TimeEntry;

use super::DayPanel;
use crate::widgets::icon_button;
use crate::{fmt, model};

impl DayPanel {
    /// A logtime, with the pencil that renames its task. Leave keeps the name HR reads.
    pub(super) fn entry(&self, entry: &TimeEntry, cx: &mut Context<Self>) -> AnyElement {
        let leave = model::service(cx)
            .settings()
            .is_leave_project(entry.project.id);
        let issue = entry.issue.as_ref().map(|i| i.id).filter(|_| !leave);
        let form = self.renaming.as_ref().map(|(form, _)| form);
        let form = form.filter(|form| form.read(cx).entry == entry.id).cloned();
        let pencil = issue.filter(|_| form.is_none()).map(|issue| {
            let of = entry.clone();
            let id = SharedString::from(format!("rename-{}", entry.id));
            icon_button(id, "codicons/edit.svg", "Đổi tên task").on_click(
                cx.listener(move |this, _, window, cx| this.open_rename(&of, issue, window, cx)),
            )
        });
        let card = entry_card(entry, pencil, cx);
        v_flex()
            .gap_2()
            .child(card)
            .children(form)
            .into_any_element()
    }
}

fn entry_card(entry: &TimeEntry, pencil: Option<Button>, cx: &App) -> impl IntoElement {
    let issue = entry.issue.as_ref();
    let parent = issue.and_then(|i| i.parent.as_ref());
    let parent = parent.map(|p| p.subject.clone().unwrap_or_else(|| format!("#{}", p.id)));
    let title = match issue {
        Some(i) => i
            .subject
            .clone()
            .unwrap_or_else(|| format!("Issue #{}", i.id)),
        None => entry.project.name.clone(),
    };
    let number = issue.map(|i| format!("#{}", i.id));
    let hours = fmt::hours(entry.hours);
    let note = entry
        .comments
        .as_deref()
        .map(str::trim)
        .filter(|n| !n.is_empty());
    let note = note
        .filter(|n| !title.to_lowercase().contains(&n.to_lowercase()))
        .map(str::to_string);
    let said = [
        Some(entry.project.name.clone()),
        parent.clone(),
        number.clone(),
        Some(title.clone()),
        Some(entry.activity.name.clone()),
        Some(hours.clone()),
        note.clone(),
    ];
    let muted = cx.theme().muted_foreground;
    v_flex()
        .id(("entry", entry.id as usize))
        .test_support()
        .aria_label(said.into_iter().flatten().collect::<Vec<_>>().join(", "))
        .flex_shrink_0()
        .gap_1()
        .p_2()
        .rounded(cx.theme().radius)
        .bg(cx.theme().muted)
        .child(
            div()
                .text_xs()
                .text_color(muted)
                .truncate()
                .child(entry.project.name.clone()),
        )
        .children(parent.map(|p| div().text_xs().text_color(muted).truncate().child(p)))
        .child(
            h_flex()
                .gap_2()
                .justify_between()
                .child(div().flex_1().min_w_0().truncate().text_sm().child(title))
                .child(
                    div()
                        .flex_shrink_0()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(hours),
                ),
        )
        .child(
            h_flex()
                .gap_2()
                .text_xs()
                .text_color(muted)
                .children(number)
                .child(div().flex_1().child(entry.activity.name.clone()))
                .children(pencil),
        )
        .children(note.map(|n| div().text_xs().child(n)))
}
