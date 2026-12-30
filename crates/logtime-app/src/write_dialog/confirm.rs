//! What the user agrees to before anything is sent.

use gpui_kit::base::{Disableable as _, TestSupportExt as _};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use logtime_service::draft::{hours_text, show_value};
use logtime_service::model::{PlanItem, SubtaskDraft, Target};

use super::{WriteDialog, heading};
use crate::{fmt, model};

/// Two columns: what it is on the left, how much on the right.
fn line(
    main: String,
    under: Option<String>,
    hours: Option<String>,
    muted: Hsla,
) -> impl IntoElement {
    h_flex()
        .items_start()
        .gap_2()
        .text_sm()
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(main)
                .children(under.map(|u| div().text_xs().text_color(muted).child(u))),
        )
        .children(hours.map(|h| {
            div()
                .flex_shrink_0()
                .font_weight(FontWeight::SEMIBOLD)
                .child(h)
        }))
}

/// The list gives way before the buttons do, in a small window.
fn list_height(window: &Window) -> Pixels {
    (window.viewport_size().height - px(330.)).clamp(px(100.), px(280.))
}

impl WriteDialog {
    fn question(&self, cx: &App) -> String {
        let (items, renames) = (&self.plan.items, self.plan.renames.len());
        let total: f64 = items.iter().map(|i| i.hours).sum();
        let mut asks = Vec::new();
        if !items.is_empty() {
            let (count, total) = (items.len(), hours_text(total));
            asks.push(format!("ghi {count} logtime, tổng {total}"));
        }
        if renames > 0 {
            asks.push(format!("đổi tên {renames} task"));
        }
        let host = fmt::host(&model::service(cx).settings().redmine_url);
        format!("Sẽ {} trên {host}.", asks.join(" và "))
    }

    fn target(&self, item: &PlanItem) -> String {
        match &item.target {
            Target::Issue { label, .. } => label.clone(),
            Target::NewSubtask { key } => {
                let mut new = self.plan.subtasks.iter();
                let named = new.find(|s| s.key == *key);
                named.map_or("task con mới".into(), |s| s.subject.clone())
            }
        }
    }

    fn subtask(
        &self,
        subtask: &SubtaskDraft,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let form = self.fields.clone();
        let fields = form.update(cx, |form, cx| form.row(&subtask.key, false, window, cx));
        let known = subtask.custom_fields.iter();
        let known = known.map(|v| format!("{}: {}", v.name, show_value(&v.value)));
        let under = format!("dưới #{} {}", subtask.parent_id, subtask.parent_subject);
        let under = std::iter::once(under).chain(known);
        let under = under.collect::<Vec<_>>().join(" · ");
        v_flex()
            .gap_1()
            .child(line(subtask.subject.clone(), Some(under), None, muted))
            .children(fields)
            .into_any_element()
    }

    /// Everything the plan does: renames, new sub-tasks, then the entries by day.
    fn contents(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let group = |title: String| {
            div()
                .pt_1()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(muted)
                .child(title)
        };
        let new = self.plan.subtasks.len();
        let subtasks: Vec<_> = self
            .plan
            .subtasks
            .iter()
            .map(|s| self.subtask(s, window, cx))
            .collect();
        let mut items: Vec<&PlanItem> = self.plan.items.iter().collect();
        items.sort_by_key(|i| i.date);
        let mut entries = Vec::new();
        let mut day = None;
        for item in items {
            if day != Some(item.date) {
                day = Some(item.date);
                entries.push(group(fmt::day_long(item.date)).into_any_element());
            }
            let target = self.target(item);
            let comment = Some(item.comments.clone()).filter(|c| !c.is_empty() && *c != target);
            let hours = Some(hours_text(item.hours));
            entries.push(line(target, comment, hours, muted).into_any_element());
        }
        let renames = self.plan.renames.iter().map(|r| {
            let after = format!("#{} {}", r.issue_id, r.after.trim());
            line(after, Some(format!("Tên cũ: {}", r.before)), None, muted)
        });
        v_flex()
            .max_h(list_height(window))
            .overflow_y_scrollbar()
            .gap_1()
            .children(renames)
            .when(new > 0, |body| {
                body.child(group(format!("Tạo {new} task con mới")))
            })
            .children(subtasks)
            .children(entries)
            .into_any_element()
    }

    pub(super) fn confirm_body(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let logs = !self.plan.items.is_empty();
        let new = !self.plan.subtasks.is_empty();
        let (title, go) = if logs {
            ("Ghi lên Redmine?", "Ghi ngay")
        } else {
            ("Đổi tên task trên Redmine?", "Đổi tên ngay")
        };
        // The requests say the same as the list: they take its place.
        let contents = (!self.previewing).then(|| self.contents(window, cx));
        let form = self.fields.read(cx);
        let blocked = (new && !self.ack) || form.unsettled();
        let note = form.note(false, cx);
        let theme = cx.theme();
        let preview = self
            .preview
            .clone()
            .filter(|_| self.previewing)
            .map(|text| {
                let requests = div()
                    .id("write-requests")
                    .test_support()
                    .aria_label(text.clone())
                    .child(text);
                v_flex()
                    .max_h(list_height(window))
                    .p_2()
                    .rounded(theme.radius)
                    .bg(theme.background)
                    .text_xs()
                    .overflow_y_scrollbar()
                    .child(requests)
            });
        let toggle = if self.previewing {
            "Ẩn request"
        } else {
            "Xem request sẽ gửi"
        };
        v_flex()
            .gap_3()
            .child(heading(title.into()))
            .child(div().text_sm().child(self.question(cx)))
            .children(contents)
            .children(note)
            .when(new, |body| {
                let tick = Checkbox::new("write-ack")
                    .label("Tôi hiểu task con đã tạo không xoá được bằng app này.")
                    .checked(self.ack)
                    .on_click(cx.listener(|this, checked, _, cx| {
                        this.ack = *checked;
                        cx.notify();
                    }));
                body.child(tick)
            })
            .child(
                h_flex().child(
                    Button::new("write-preview")
                        .ghost()
                        .small()
                        .label(toggle)
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_preview(cx))),
                ),
            )
            .children(preview)
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("write-cancel")
                            .label("Huỷ")
                            .on_click(cx.listener(|this, _, window, cx| this.close(window, cx))),
                    )
                    .child(
                        Button::new("write-confirm")
                            .primary()
                            .label(go)
                            .disabled(blocked)
                            .on_click(cx.listener(|this, _, _, cx| this.send(cx))),
                    ),
            )
            .into_any_element()
    }
}
