//! Chat messages as report text.

use chrono::{DateTime, Datelike as _, Local, NaiveDate, Utc};

use crate::ChatMessage;

const WEEKDAYS: [&str; 7] = [
    "Thứ hai",
    "Thứ ba",
    "Thứ tư",
    "Thứ năm",
    "Thứ sáu",
    "Thứ bảy",
    "Chủ nhật",
];

/// The local day a message was sent.
pub fn sent_on(message: &ChatMessage) -> NaiveDate {
    local(message.create_time).date_naive()
}

/// "Thứ hai 26/10/2026 17:05", local time.
pub fn sent_at(message: &ChatMessage) -> String {
    let at = local(message.create_time);
    let day = at.weekday().num_days_from_monday() as usize;
    format!("{} {}", WEEKDAYS[day], at.format("%d/%m/%Y %H:%M"))
}

/// Each message as report text; the send time dates the ones that name no day.
pub fn blocks(messages: &[ChatMessage]) -> Vec<String> {
    let block = |m: &ChatMessage| format!("[Gửi lúc {}]\n{}", sent_at(m), m.text.trim());
    messages.iter().map(block).collect()
}

/// Adds blocks to the report, leaving out those already in it. The new text and how many were added.
pub fn append(text: &str, blocks: &[String]) -> (String, usize) {
    let squash = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let have = squash(text);
    let fresh = blocks.iter().filter(|b| !have.contains(&squash(b)));
    let fresh: Vec<&str> = fresh.map(String::as_str).collect();
    if fresh.is_empty() {
        return (text.to_string(), 0);
    }
    let joined = fresh.join("\n\n");
    let text = match text.trim() {
        "" => joined,
        _ => format!("{}\n\n{joined}", text.trim_end()),
    };
    (text, fresh.len())
}

fn local(at: DateTime<Utc>) -> DateTime<Local> {
    at.with_timezone(&Local)
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone as _;

    use super::*;

    fn message(day: u32, text: &str) -> ChatMessage {
        let at = Local.with_ymd_and_hms(2026, 10, day, 17, 5, 0).unwrap();
        ChatMessage {
            name: format!("spaces/T/messages/{day}"),
            text: text.into(),
            create_time: at.with_timezone(&Utc),
        }
    }

    #[test]
    fn messages_become_report_text_once() {
        let monday = message(26, " Sửa feedback\ncông nợ \n");
        assert_eq!(
            sent_on(&monday),
            NaiveDate::from_ymd_opt(2026, 10, 26).unwrap()
        );
        assert_eq!(sent_at(&monday), "Thứ hai 26/10/2026 17:05");
        let list = blocks(&[monday, message(25, "Họp")]);
        assert_eq!(
            list,
            [
                "[Gửi lúc Thứ hai 26/10/2026 17:05]\nSửa feedback\ncông nợ",
                "[Gửi lúc Chủ nhật 25/10/2026 17:05]\nHọp",
            ]
        );

        let (text, added) = append("", &list[..1]);
        assert_eq!((text.as_str(), added), (list[0].as_str(), 1));
        // Fetched again, with the spaces the user changed since.
        let typed = format!("Của tôi\n{}  \n", list[0].replace('\n', "\n  "));
        let (text, added) = append(&typed, &list);
        assert_eq!(added, 1);
        assert_eq!(text, format!("{}\n\n{}", typed.trim_end(), list[1]));
        assert_eq!(append(&text, &list), (text.clone(), 0));
    }
}
