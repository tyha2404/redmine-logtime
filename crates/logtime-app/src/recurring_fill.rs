//! "Ghi việc lặp lại": the month's recurring work still due, ticked, written at once.

use std::collections::HashSet;
use std::rc::Rc;

use gpui_kit::base::Disableable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::*;
use logtime_core::recurring::FixedEntry;
use logtime_service::draft::{hours_text, recurring_plan, subject_of};

use crate::widgets::{Tone, note};
use crate::{fmt, model, write_dialog};

struct RecurringFill {
    entries: Vec<FixedEntry>,
    /// Unticked entries, by their place in `entries`.
    off: HashSet<usize>,
}

pub fn open(month: u32, entries: Vec<FixedEntry>, window: &mut Window, cx: &mut App) {
    let fill = cx.new(|_| RecurringFill {
        entries,
        off: HashSet::new(),
    });
    window.open_dialog(cx, move |frame, _, _| {
        frame
            .title(format!("Ghi việc lặp lại tháng {month}"))
            .w(px(520.))
            .close_button(false)
            .overlay_closable(false)
            .child(fill.clone())
    });
}

impl RecurringFill {
    fn toggle(&mut self, places: &[usize], on: bool, cx: &mut Context<Self>) {
        for place in places {
            if on {
                self.off.remove(place);
            } else {
                self.off.insert(*place);
            }
        }
        cx.notify();
    }

    fn picked(&self) -> Vec<FixedEntry> {
        let entries = self.entries.iter().enumerate();
        let on = entries.filter(|(n, _)| !self.off.contains(n));
        on.map(|(_, entry)| entry.clone()).collect()
    }

    /// One switch per task, for "I skipped every daily this month".
    fn tasks(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut ids: Vec<&str> = Vec::new();
        for entry in &self.entries {
            if !ids.contains(&entry.id.as_str()) {
                ids.push(&entry.id);
            }
        }
        let task = |id: &str| {
            let mine = self.entries.iter().enumerate();
            let places: Rc<[usize]> = mine.filter(|(_, e)| e.id == id).map(|(n, _)| n).collect();
            let on = places.iter().filter(|n| !self.off.contains(n)).count();
            let entry = &self.entries[places[0]];
            let (subject, hours) = (subject_of(&entry.label), hours_text(entry.hours));
            let label = format!("{subject} · {hours} · {on}/{} ngày", places.len());
            let all = places.len();
            Checkbox::new(SharedString::from(format!("rfill-task-{id}")))
                .label(label)
                .checked(on == all)
                .indeterminate(on > 0 && on < all)
                .on_click(cx.listener(move |this, on: &bool, _, cx| {
                    this.toggle(&places, *on, cx);
                }))
                .into_any_element()
        };
        ids.into_iter().map(task).collect()
    }

    fn row(&self, n: usize, entry: &FixedEntry, cx: &mut Context<Self>) -> AnyElement {
        let day = fmt::day_long(entry.date);
        let (subject, hours) = (subject_of(&entry.label), hours_text(entry.hours));
        let id = format!("rfill-rec|{}|{}", entry.id, entry.date);
        Checkbox::new(SharedString::from(id))
            .label(format!("{day} · {subject} · {hours}"))
            .checked(!self.off.contains(&n))
            .on_click(cx.listener(move |this, on: &bool, _, cx| this.toggle(&[n], *on, cx)))
            .into_any_element()
    }
}

impl Render for RecurringFill {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let picked = self.picked();
        let total = hours_text(picked.iter().map(|e| e.hours).sum());
        let (count, all) = (picked.len(), self.entries.len());
        let rows: Vec<_> = self
            .entries
            .iter()
            .enumerate()
            .map(|(n, entry)| self.row(n, entry, cx))
            .collect();
        let intro = "Các ngày làm việc tới hôm nay chưa có giờ trên issue của việc lặp lại. Bỏ chọn những ngày bạn không làm.";
        let summary = format!("Đã chọn {count}/{all} mục · {total}");
        let confirm = Button::new("rfill-confirm")
            .primary()
            .label(format!("Ghi {count} mục ({total})"))
            .disabled(count == 0)
            .on_click(cx.listener(|this, _, window, cx| {
                let plan = recurring_plan(&this.picked(), &model::service(cx).settings());
                window.close_dialog(cx);
                write_dialog::ask(plan, |_, _| {}, window, cx);
            }));
        v_flex()
            .gap_3()
            .child(div().text_sm().child(intro))
            .child(v_flex().gap_1().children(self.tasks(cx)))
            .child(note("rfill-count", summary, Tone::Plain, cx))
            .child(
                v_flex()
                    .max_h(px(240.))
                    .overflow_y_scrollbar()
                    .gap_1()
                    .p_2()
                    .rounded(cx.theme().radius)
                    .bg(cx.theme().background)
                    .children(rows),
            )
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("rfill-cancel")
                            .label("Huỷ")
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(confirm),
            )
    }
}
