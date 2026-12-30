//! What the result leaves to the user: missing days, questions, and work already logged.

use gpui_kit::component::v_flex;
use gpui_kit::*;
use logtime_service::ReportView;

use crate::fmt;
use crate::widgets::{Tone, card, note, section};

/// Workdays nothing was reported for: they are not filled from the week's plan.
pub fn missing(view: &ReportView, cx: &App) -> Option<AnyElement> {
    let days: Vec<_> = view.missing.iter().map(|d| fmt::day_short(*d)).collect();
    let which = match days.len() {
        0 => return None,
        1 => "ngày",
        _ => "các ngày",
    };
    let days = days.join(", ");
    let text = format!(
        "Không có báo cáo cho {days}. App không tự điền việc từ kế hoạch tuần vào {which} này. Nếu anh/chị nghỉ, dùng Xin nghỉ trên Lịch tháng. Nếu có làm, thêm báo cáo ngày rồi phân tích lại."
    );
    let line = note("report-missing", text, Tone::Warn, cx);
    Some(card(cx).child(line).into_any_element())
}

pub fn questions(view: &ReportView, cx: &App) -> Option<AnyElement> {
    let questions = &view.analysis.questions;
    if questions.is_empty() {
        return None;
    }
    let lines = questions.iter().map(|q| format!("• {q}"));
    let text = lines.collect::<Vec<_>>().join("\n");
    let title = "Cần anh/chị kiểm tra (sửa báo cáo rồi chạy lại nếu cần)";
    let list = note("report-questions", text, Tone::Plain, cx);
    let group = card(cx).child(section(title)).child(list);
    Some(group.into_any_element())
}

/// Work left out of every day because it is on Redmine already.
pub fn skipped(view: &ReportView, cx: &App) -> Option<AnyElement> {
    let tasks = view.tasks.iter().filter(|t| t.task.days.is_empty());
    let lines: Vec<String> = tasks
        .map(|t| {
            let why = t.duplicates.iter();
            let why = why.map(|d| format!(" · {}: {}", fmt::day_short(d.date), d.reason));
            format!("{}{}", t.task.text, why.collect::<String>())
        })
        .collect();
    if lines.is_empty() {
        return None;
    }
    let list = note("report-skipped", lines.join("\n"), Tone::Muted, cx);
    let group = v_flex()
        .gap_1()
        .child(section("Đã log trước đó, không ghi lại"))
        .child(list);
    Some(group.into_any_element())
}
