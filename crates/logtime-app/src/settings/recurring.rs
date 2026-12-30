//! What is logged without being asked each time: the defaults and the work of fixed weekdays.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::InputState;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::*;
use logtime_core::RecurringTask;
use logtime_service::IssueBrief;
use logtime_service::draft::{hours_text, subject_of};
use redmine_client::Activity;

use super::card;
use super::work::toggle;
use super::{SettingsPage, grows, hint, number, number_text};
use crate::issue_picker::{IssuePicker, Picked, title};
use crate::model;
use crate::widgets::{Choice, Tone, field, note, section};

/// One recurring task on the form.
pub(super) struct RecurringRow {
    task: RecurringTask,
    issue: Entity<IssuePicker>,
    hours: Entity<InputState>,
    comments: Entity<InputState>,
    _subs: Vec<Subscription>,
}

impl RecurringRow {
    /// `n` names its elements.
    fn new(
        n: usize,
        task: RecurringTask,
        window: &mut Window,
        cx: &mut Context<SettingsPage>,
    ) -> Self {
        let issue = cx.new(|cx| {
            let name = format!("recurring-{n}-issue");
            let mut picker = IssuePicker::new(name, window, cx).remote();
            picker.empty_text("Gõ #id hoặc tên issue để tìm");
            let known = (task.issue_id != 0).then(|| IssueBrief {
                id: task.issue_id,
                subject: subject_of(&task.label).to_string(),
                ..Default::default()
            });
            picker.set(known, Vec::new(), cx);
            picker
        });
        let mut boxed = |hint: &'static str, text: String| {
            cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(hint)
                    .default_value(text)
            })
        };
        let hours = boxed("0.5", number_text(task.hours));
        let comments = boxed("Như tên issue", task.comments.clone());
        let id = task.id.clone();
        let picked = cx.subscribe(&issue, move |page, _, event: &Picked, cx| {
            let row = page.recurring.iter_mut().find(|r| r.task.id == id);
            if let (Some(row), Some(issue)) = (row, &event.0) {
                row.task.issue_id = issue.id;
                row.task.label = title(issue);
                page.changed(cx);
            }
        });
        let subs = vec![
            picked,
            SettingsPage::watch(&hours, cx),
            SettingsPage::watch(&comments, cx),
        ];
        Self {
            task,
            issue,
            hours,
            comments,
            _subs: subs,
        }
    }

    pub(super) fn collect(&self, cx: &App) -> RecurringTask {
        RecurringTask {
            hours: number(&SettingsPage::typed(&self.hours, cx)),
            comments: SettingsPage::typed(&self.comments, cx),
            ..self.task.clone()
        }
    }
}

fn new_id() -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    format!("r{}", now.unwrap_or_default().as_nanos())
}

impl SettingsPage {
    pub(super) fn fill_recurring(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_recurring(self.draft.recurring.clone(), window, cx);
    }

    fn set_recurring(
        &mut self,
        tasks: Vec<RecurringTask>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tasks = tasks.into_iter().enumerate();
        let rows = tasks.map(|(n, task)| RecurringRow::new(n, task, window, cx));
        self.recurring = rows.collect();
    }

    /// Work never defaults to an activity of leave.
    fn work_activities(&self) -> Vec<Activity> {
        let leave = |a: &Activity| {
            let mut kinds = self.draft.leave_types.iter();
            kinds.any(|k| k.activity_id == Some(a.id))
                && Some(a.id) != self.draft.default_activity_id
        };
        let all = self.lists.activities.iter();
        all.filter(|a| !leave(a)).cloned().collect()
    }

    /// A list of `named` things after a first row for none of them.
    fn choice(
        &self,
        id: String,
        none: &'static str,
        named: Vec<(u32, String)>,
        chosen: Option<u32>,
        cx: &mut Context<Self>,
        set: impl Fn(&mut Self, Option<u32>) + 'static,
    ) -> Choice {
        let ids: Vec<u32> = named.iter().map(|(id, _)| *id).collect();
        let names = named.into_iter().map(|(_, name)| name);
        let at = chosen.map(|id| ids.iter().position(|x| *x == id));
        let page = cx.entity();
        let offline = ids.is_empty();
        Choice::new(
            id,
            std::iter::once(none.to_string()).chain(names),
            at.map_or(Some(0), |at| at.map(|at| at + 1)),
            move |picked, _, cx| {
                page.update(cx, |page, cx| {
                    set(
                        page,
                        picked.checked_sub(1).and_then(|at| ids.get(at)).copied(),
                    );
                    page.changed(cx);
                });
            },
        )
        .empty(chosen.map_or_else(String::new, |id| format!("#{id}")))
        .disabled(offline)
    }

    pub(super) fn defaults(&self, cx: &mut Context<Self>) -> AnyElement {
        let activities = self.work_activities();
        let activities = activities.into_iter().map(|a| (a.id, a.name)).collect();
        let activity = self.choice(
            "settings-activity".into(),
            "Chưa chọn",
            activities,
            self.draft.default_activity_id,
            cx,
            |page, id| page.draft.default_activity_id = id,
        );
        let trackers = self.lists.trackers.iter();
        let trackers = trackers.map(|t| (t.id, t.name.clone())).collect();
        let tracker = self.choice(
            "settings-tracker".into(),
            "Chưa chọn",
            trackers,
            self.draft.subtask_tracker_id,
            cx,
            |page, id| page.draft.subtask_tracker_id = id,
        );
        let intro = "Dùng khi app tạo task con cho công việc và ghi logtime lên Redmine.";
        card(cx)
            .child(section("Ghi giờ mặc định"))
            .child(hint(intro, cx))
            .child(
                h_flex()
                    .flex_wrap()
                    .items_start()
                    .gap_3()
                    .child(grows(field(
                        "Hoạt động mặc định khi ghi công việc",
                        activity,
                        cx,
                    )))
                    .child(grows(field("Tracker khi tạo task con", tracker, cx))),
            )
            .child(self.memory(cx))
            .into_any_element()
    }

    /// The tasks remembered from earlier writes, used by "Khớp nhanh" and the AI.
    fn memory(&self, cx: &mut Context<Self>) -> AnyElement {
        let count = self.remembered;
        if count == 0 {
            let text = "App sẽ nhớ task cha và task con của mỗi việc bạn ghi từ báo cáo, để lần sau khớp nhanh không cần AI.";
            return note("memory-count", text, Tone::Muted, cx);
        }
        let text = format!(
            "App đã nhớ task cha và task con của {count} việc bạn từng ghi, dùng cho Khớp nhanh và gợi ý cho AI."
        );
        let forget = if self.forgetting_tasks {
            Button::new("memory-confirm")
                .danger()
                .label(format!("Xác nhận quên {count} việc"))
                .on_click(cx.listener(|this, _, _, cx| {
                    let service = model::service(cx);
                    if let Err(failure) = service.forget_memory() {
                        this.said = Some((failure.message.into(), Tone::Bad));
                    }
                    this.remembered = service.memory_count().unwrap_or_default();
                    this.forgetting_tasks = false;
                    cx.notify();
                }))
        } else {
            Button::new("memory-forget")
                .label("Quên hết")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.forgetting_tasks = true;
                    cx.notify();
                }))
        };
        v_flex()
            .gap_1()
            .child(note("memory-count", text, Tone::Muted, cx))
            .child(h_flex().child(forget.small()))
            .into_any_element()
    }

    fn recurring_row(&self, n: usize, cx: &mut Context<Self>) -> AnyElement {
        let row = &self.recurring[n];
        let task = &row.task;
        let every_day = task.weekdays.is_empty();
        let weekdays = Self::weekdays(
            format!("recurring-{n}-day"),
            &self.draft.workdays,
            &task.weekdays,
            cx,
            move |page, day| toggle(&mut page.recurring[n].task.weekdays, day),
        );
        let activities = self.work_activities();
        let activities = activities.into_iter().map(|a| (a.id, a.name)).collect();
        let activity = self.choice(
            format!("recurring-{n}-activity"),
            "Mặc định",
            activities,
            task.activity_id,
            cx,
            move |page, id| page.recurring[n].task.activity_id = id,
        );
        let hours = SharedString::from(format!("recurring-{n}-hours"));
        let hours = Self::text_box(hours, &row.hours, cx);
        let comments = SharedString::from(format!("recurring-{n}-comments"));
        let comments = Self::text_box(comments, &row.comments, cx);
        let paused = Checkbox::new(SharedString::from(format!("recurring-{n}-paused")))
            .label("Tạm dừng")
            .checked(task.paused)
            .on_click(cx.listener(move |this, checked, _, cx| {
                this.recurring[n].task.paused = *checked;
                this.changed(cx);
            }));
        let remove = Button::new(SharedString::from(format!("recurring-{n}-remove")))
            .small()
            .ghost()
            .label("Xoá")
            .on_click(cx.listener(move |this, _, window, cx| {
                let mut tasks: Vec<_> = this.recurring.iter().map(|r| r.collect(cx)).collect();
                tasks.remove(n);
                this.set_recurring(tasks, window, cx);
                this.changed(cx);
            }));
        let days = match every_day {
            true => "Mọi ngày làm việc, hoặc chọn ngày",
            false => "Vào các ngày",
        };
        v_flex()
            .gap_2()
            .pt_2()
            .border_t_1()
            .border_color(cx.theme().border)
            .child(field("Issue", row.issue.clone(), cx))
            .child(
                h_flex()
                    .flex_wrap()
                    .items_start()
                    .gap_3()
                    .child(field("Số giờ", hours, cx).w(px(90.)))
                    .child(field(days, weekdays, cx))
                    .child(grows(field("Hoạt động", activity, cx))),
            )
            .child(field("Ghi chú", comments, cx))
            .child(h_flex().gap_3().child(paused).child(remove))
            .into_any_element()
    }

    pub(super) fn recurring_card(&self, cx: &mut Context<Self>) -> AnyElement {
        let intro = "Việc cố định theo ngày trong tuần như daily hay họp sprint. Khi phân tích báo cáo, app tự thêm vào mỗi ngày và trừ giờ trước khi chia cho các việc khác; trên Lịch tháng có nút ghi nhanh cho ngày còn thiếu.";
        let rows: Vec<_> = (0..self.recurring.len())
            .map(|n| self.recurring_row(n, cx))
            .collect();
        let none = rows.is_empty().then(|| {
            let text = "Chưa có việc lặp lại. Bấm “Thêm việc lặp lại” để khai báo việc đầu tiên.";
            note("recurring-none", text, Tone::Muted, cx)
        });
        let quota = number(&Self::typed(&self.boxes.hours, cx));
        let tasks = self.recurring.iter().map(|r| r.collect(cx));
        let daily: f64 = tasks
            .filter(|t| !t.paused && t.weekdays.is_empty())
            .map(|t| t.hours)
            .sum();
        let heavy = (daily > quota / 2.0).then(|| {
            let (daily, quota) = (hours_text(daily), hours_text(quota));
            let text = format!(
                "Việc lặp lại mỗi ngày đã chiếm {daily} trên {quota}; báo cáo sẽ còn ít giờ để chia."
            );
            note("recurring-heavy", text, Tone::Warn, cx)
        });
        let add = Button::new("recurring-add")
            .small()
            .label("Thêm việc lặp lại")
            .on_click(cx.listener(|this, _, window, cx| {
                let task = RecurringTask {
                    id: new_id(),
                    hours: 0.5,
                    ..Default::default()
                };
                let row = RecurringRow::new(this.recurring.len(), task, window, cx);
                this.recurring.push(row);
                this.changed(cx);
            }));
        card(cx)
            .child(section("Việc lặp lại"))
            .child(hint(intro, cx))
            .children(none)
            .children(rows)
            .children(heavy)
            .child(h_flex().child(add))
            .into_any_element()
    }
}
