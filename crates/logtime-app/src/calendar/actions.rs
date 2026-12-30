//! What can be written for the whole month, under the grid.

use chrono::Datelike as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::{Sizable as _, h_flex};
use gpui_kit::*;
use logtime_core::calendar::MonthSummary;
use logtime_core::missing::short_days;
use logtime_core::recurring::still_due;

use super::{CalendarPage, Fill};
use crate::model::calendar::today;
use crate::{model, recurring_fill};

impl CalendarPage {
    pub(super) fn month_actions(
        &self,
        summary: &MonthSummary,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let settings = model::service(cx).settings();
        let short = short_days(summary, today());
        let due = still_due(&settings, summary, today());
        if short.is_empty() && due.is_empty() {
            return None;
        }
        let month = self.model.read(cx).month.month();
        let recurring = (!due.is_empty()).then(|| {
            Button::new("calendar-recurring")
                .small()
                .label(format!("Ghi {} việc lặp lại", due.len()))
                .tooltip("Chọn ngày và việc trước khi ghi")
                .on_click(move |_, window, cx| {
                    recurring_fill::open(month, due.clone(), window, cx);
                })
        });
        let fill = (!short.is_empty()).then(|| {
            Button::new("calendar-fill")
                .small()
                .label(format!("Điền {} ngày thiếu", short.len()))
                .tooltip("Lấy báo cáo của các ngày này từ Google Chat rồi khớp nhanh")
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(Fill(short.clone()))))
        });
        let row = h_flex()
            .flex_shrink_0()
            .flex_wrap()
            .justify_end()
            .gap_2()
            .children(recurring)
            .children(fill);
        Some(row.into_any_element())
    }
}
