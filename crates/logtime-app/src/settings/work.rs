//! "Lịch & nghỉ phép": the hours and days of work, holidays and the kinds of leave.

use gpui_kit::base::Disableable as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{InputState, Textarea};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::*;
use logtime_core::leave::{self, Span};
use logtime_core::{LeaveType, default_allowance};
use logtime_service::settings::{Group, Invalid};

use super::card;
use super::{SettingsPage, grows, hint, number, number_text, said};
use crate::model::calendar::today;
use crate::widgets::{Choice, Tone, field, note, section, text_box, toggle as toggle_button};
use crate::{model, runtime};

pub(super) const WEEKDAYS: [&str; 7] = ["T2", "T3", "T4", "T5", "T6", "T7", "CN"];

/// One kind of leave on the form.
pub(super) struct LeaveRow {
    kind: LeaveType,
    days: Entity<InputState>,
    _sub: Subscription,
}

/// The days a year shown for `kind`: its own, else the usual ones.
fn shown_days(kind: &LeaveType) -> String {
    let days = kind.days_per_year.or_else(|| default_allowance(&kind.key));
    days.map_or_else(String::new, number_text)
}

impl LeaveRow {
    fn new(kind: LeaveType, window: &mut Window, cx: &mut Context<SettingsPage>) -> Self {
        let shown = shown_days(&kind);
        let days = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Không giới hạn")
                .default_value(shown)
        });
        let _sub = SettingsPage::watch(&days, cx);
        Self { kind, days, _sub }
    }

    pub(super) fn collect(&self, cx: &App) -> LeaveType {
        let typed = SettingsPage::typed(&self.days, cx);
        let mut kind = self.kind.clone();
        if typed != shown_days(&kind) {
            kind.days_per_year = (!typed.trim().is_empty()).then(|| number(&typed));
        }
        kind
    }
}

impl SettingsPage {
    pub(super) fn work(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        vec![self.schedule(cx), self.leave_card(cx)]
    }

    pub(super) fn fill_leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let kinds = self.draft.leave_types.clone();
        let rows = kinds
            .into_iter()
            .map(|kind| LeaveRow::new(kind, window, cx));
        self.leave = rows.collect();
    }

    pub(super) fn check_leave(&self, cx: &App) -> Result<(), Invalid> {
        let wrong = |days: f64| !(days.is_finite() && days >= 0.0);
        let kinds = self.leave.iter().map(|row| row.collect(cx));
        match kinds
            .into_iter()
            .find(|k| k.days_per_year.is_some_and(wrong))
        {
            None => Ok(()),
            Some(kind) => Err(Invalid {
                group: Group::Work,
                message: format!(
                    "Số ngày {} mỗi năm phải là số từ 0 trở lên, hoặc để trống.",
                    kind.label.to_lowercase()
                ),
            }),
        }
    }

    /// Seven toggles; the pressed ones are `chosen`. Buttons are `{id}-{weekday}`, Monday is 1.
    pub(super) fn weekdays(
        id: impl Into<SharedString>,
        offered: &[u8],
        chosen: &[u8],
        cx: &mut Context<Self>,
        toggle: impl Fn(&mut Self, u8) + Clone + 'static,
    ) -> AnyElement {
        let id = id.into();
        let buttons = offered.iter().map(|&day| {
            let toggle = toggle.clone();
            let label = WEEKDAYS[usize::from(day.clamp(1, 7)) - 1];
            toggle_button(format!("{id}-{day}"), label, chosen.contains(&day), cx).on_click(
                cx.listener(move |this, _, _, cx| {
                    toggle(this, day);
                    this.changed(cx);
                }),
            )
        });
        let buttons: Vec<_> = buttons.collect();
        h_flex()
            .flex_wrap()
            .gap_1()
            .children(buttons)
            .into_any_element()
    }

    fn schedule(&self, cx: &mut Context<Self>) -> AnyElement {
        let all = [1, 2, 3, 4, 5, 6, 7];
        let days = Self::weekdays(
            "settings-weekday",
            &all,
            &self.draft.workdays.clone(),
            cx,
            |this, day| toggle(&mut this.draft.workdays, day),
        );
        let hours = Self::text_box("settings-hours", &self.boxes.hours, cx);
        let holidays = text_box(
            "settings-holidays",
            &self.boxes.holidays,
            self.boxes.holidays.read(cx).value(),
            Textarea::new(&self.boxes.holidays),
        );
        card(cx)
            .child(section("Lịch làm việc"))
            .child(
                h_flex()
                    .flex_wrap()
                    .items_start()
                    .gap_3()
                    .child(field("Số giờ mỗi ngày", hours, cx).flex_1().min_w(px(120.)))
                    .child(field("Các ngày làm việc trong tuần", days, cx)),
            )
            .child(field(
                "Ngày lễ, mỗi dòng một ngày (2026-09-02 hoặc 02/09/2026)",
                holidays,
                cx,
            ))
            .into_any_element()
    }

    fn find_leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.finding_leave = true;
        self.leave_said = None;
        cx.notify();
        let service = model::service(cx);
        cx.spawn_in(window, async move |page, cx| {
            let answer = runtime::run(async move { service.discover_leave().await }).await;
            let _ = page.update_in(cx, |page, window, cx| {
                page.finding_leave = false;
                page.leave_said = Some(match answer {
                    Ok(found) => {
                        let count = found.types.len();
                        page.draft.leave_types = found.types;
                        page.fill_leave(window, cx);
                        let named = found.name.as_ref();
                        let named = named.map(|n| format!(", tên của bạn “{n}”"));
                        let unnamed = Self::typed(&page.boxes.leave_name, cx).trim().is_empty();
                        if let Some(name) = found.name.filter(|_| unnamed) {
                            let input = &page.boxes.leave_name;
                            input.update(cx, |input, cx| input.set_value(name, window, cx));
                        }
                        let named = named.unwrap_or_default();
                        let text =
                            format!("Tìm thấy {count} loại nghỉ{named}. Bấm “Lưu cài đặt” để giữ.");
                        (text.into(), Tone::Good)
                    }
                    Err(failure) => (failure.message.into(), Tone::Bad),
                });
                page.changed(cx);
            });
        })
        .detach();
    }

    fn leave_line(&self, n: usize, cx: &mut Context<Self>) -> AnyElement {
        let row = &self.leave[n];
        let kind = &row.kind;
        let activities = &self.lists.activities;
        let names = activities.iter().map(|a| a.name.clone());
        let names = std::iter::once("Hoạt động mặc định".to_string()).chain(names);
        let ids: Vec<u32> = activities.iter().map(|a| a.id).collect();
        let at = kind.activity_id.map(|id| ids.iter().position(|x| *x == id));
        // An activity that is not in the list any more is still said.
        let chosen = at.map_or(Some(0), |at| at.map(|at| at + 1));
        let page = cx.entity();
        let activity = Choice::new(
            format!("leave-activity-{}", kind.key),
            names,
            chosen,
            move |picked, _, cx| {
                page.update(cx, |page, cx| {
                    let id = picked.checked_sub(1).and_then(|at| ids.get(at)).copied();
                    page.leave[n].kind.activity_id = id;
                    page.changed(cx);
                });
            },
        )
        .empty(
            kind.activity_id
                .map_or_else(String::new, |id| format!("#{id}")),
        );
        let days = SharedString::from(format!("leave-days-{}", kind.key));
        let days = Self::text_box(days, &row.days, cx);
        let muted = cx.theme().muted_foreground;
        h_flex()
            .flex_wrap()
            .items_end()
            .gap_2()
            .child(
                v_flex()
                    .flex_1()
                    .min_w(px(160.))
                    .text_sm()
                    .child(kind.label.clone())
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(kind.project_name.clone()),
                    ),
            )
            .child(field("Ngày mỗi năm", days, cx).w(px(130.)))
            .child(grows(field("Hoạt động khi ghi", activity, cx)))
            .into_any_element()
    }

    fn leave_card(&self, cx: &mut Context<Self>) -> AnyElement {
        let intro = "Mỗi tháng HR mở một task cha cho từng loại nghỉ. Khi xin nghỉ, app tạo một issue cho ngày đó dưới task cha của tháng rồi ghi giờ vào. Giờ ghi trong các project này được tính là ngày nghỉ trên lịch.";
        let none = self.leave.is_empty();
        let find = Button::new("settings-leave-find")
            .small()
            .label(match (self.finding_leave, none) {
                (true, _) => "Đang tìm…",
                (false, true) => "Tìm trên Redmine",
                (false, false) => "Tìm lại trên Redmine",
            })
            .disabled(self.finding_leave || !model::service(cx).is_configured())
            .on_click(cx.listener(|this, _, window, cx| this.find_leave(window, cx)));
        let empty = none.then(|| {
            let text = "Chưa có loại nghỉ nào. Bấm “Tìm trên Redmine” để app tự tìm.";
            note("settings-leave-none", text, Tone::Muted, cx)
        });
        let lines: Vec<_> = (0..self.leave.len())
            .map(|n| self.leave_line(n, cx))
            .collect();
        let name = Self::text_box("settings-leave-name", &self.boxes.leave_name, cx);
        let example = self.leave.first().map(|row| {
            let name = Self::typed(&self.boxes.leave_name, cx);
            let subject = leave::subject(&name, &row.kind.verb, today(), Span::Full);
            note(
                "settings-leave-example",
                format!("Ví dụ: {subject}"),
                Tone::Muted,
                cx,
            )
        });
        card(cx)
            .child(section("Nghỉ phép"))
            .child(hint(intro, cx))
            .children(empty)
            .children(lines)
            .child(field("Tên của bạn trong tiêu đề issue nghỉ", name, cx))
            .children(example)
            .children(said("settings-leave-note", &self.leave_said, cx))
            .child(h_flex().child(find))
            .into_any_element()
    }
}

/// Adds `day`, or takes it away, keeping the week's order.
pub(super) fn toggle(days: &mut Vec<u8>, day: u8) {
    if days.contains(&day) {
        days.retain(|d| *d != day);
    } else {
        days.push(day);
        days.sort_unstable();
    }
}
