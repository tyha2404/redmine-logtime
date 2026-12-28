//! Work report (weekly + daily) → tasks with parent issues and per-day
//! weights. Hours are NOT decided by the model; see `logtime_core::planner`.

use chrono::NaiveDate;
use std::collections::BTreeMap;

use crate::memory::key;
use logtime_core::planner::{self, Allocation, Demand};
use logtime_core::recurring::FixedEntry;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// What kind of text says the work was done on a date.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DaySource {
    /// A report for that very day.
    #[default]
    Report,
    /// A look back at a range of dates.
    Summary,
    /// What was going to be done, such as the week's opening message.
    Plan,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DayWeight {
    pub date: NaiveDate,
    pub weight: f64,
    #[serde(default)]
    pub source: DaySource,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ReportTask {
    /// Same work on several days shares one key → one sub-task.
    pub key: String,
    pub text: String,
    #[serde(default)]
    pub project_hint: String,
    pub parent_issue_id: Option<u32>,
    #[serde(default)]
    pub parent_confidence: f64,
    #[serde(default)]
    pub parent_reason: String,
    /// The developer's own sub-task under that parent, when one already exists.
    pub existing_subtask_id: Option<u32>,
    #[serde(default)]
    pub subtask_subject: String,
    #[serde(default)]
    pub comment: String,
    /// Time-entry activity the model picked from the list it was given.
    #[serde(default)]
    pub activity_id: Option<u32>,
    pub days: Vec<DayWeight>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LeaveDay {
    pub date: NaiveDate,
    pub hours: f64,
    /// "annual" (planned), "sick" (unplanned or ill) or "unpaid".
    #[serde(default)]
    pub kind: Option<String>,
}

/// A line of a day's report that "Khớp nhanh" does not write.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Unmatched {
    pub date: NaiveDate,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ReportAnalysis {
    pub period_from: NaiveDate,
    pub period_to: NaiveDate,
    #[serde(default)]
    pub leave: Vec<LeaveDay>,
    #[serde(default)]
    pub questions: Vec<String>,
    /// Dates the user did report on, also when none of the work was recognised
    /// or all of it is already logged. Filled by the app, not the model.
    #[serde(default)]
    pub reported: Vec<NaiveDate>,
    /// Work a quick match did not recognise; its share of the day stays free.
    #[serde(default)]
    pub unmatched: Vec<Unmatched>,
    /// Leave a quick match read on its own day but does not write.
    #[serde(default)]
    pub unwritten_leave: Vec<Unmatched>,
    pub tasks: Vec<ReportTask>,
}

impl ReportAnalysis {
    /// Planner input for the tasks that are not excluded.
    pub fn demands(&self, excluded: &[String]) -> Vec<Demand> {
        self.tasks
            .iter()
            .filter(|t| !excluded.contains(&t.key))
            .flat_map(|t| {
                t.days.iter().map(|d| Demand {
                    task: t.key.clone(),
                    date: d.date,
                    weight: d.weight,
                })
            })
            .collect()
    }
}

/// Free hours of one day in the report period, after what is already logged
/// and any leave.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DayCapacity {
    pub date: NaiveDate,
    pub workday: bool,
    pub existing_hours: f64,
    pub leave_hours: f64,
    pub capacity: f64,
    /// Part of `capacity` that is not planned: it belongs to work or leave
    /// the report names but the app did not recognise.
    #[serde(default)]
    pub reserved: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DayPlan {
    pub date: NaiveDate,
    pub capacity: f64,
    pub existing_hours: f64,
    pub leave_hours: f64,
    pub allocations: Vec<Allocation>,
    pub warnings: Vec<String>,
}

/// Workdays with free hours that the user neither reported on nor took off.
/// Nothing is filled in for them: they may have been days off.
pub fn missing_days(analysis: &ReportAnalysis, days: &[DayCapacity]) -> Vec<NaiveDate> {
    days.iter()
        .filter(|d| d.workday && d.capacity > 0.0 && !analysis.reported.contains(&d.date))
        .map(|d| d.date)
        .collect()
}

/// Smallest piece of time the planner hands out.
const STEP: f64 = 0.5;

fn fixed_on(fixed: &[FixedEntry], date: NaiveDate) -> f64 {
    fixed
        .iter()
        .filter(|f| f.date == date)
        .map(|f| f.hours)
        .sum()
}

/// Keeps half a day free where the report tells of leave that is not
/// written. Goes before recurring work and `reserve_unmatched`.
pub fn reserve_leave(analysis: &ReportAnalysis, days: &mut [DayCapacity], hours_per_day: f64) {
    for day in days {
        if analysis.unwritten_leave.iter().any(|l| l.date == day.date) {
            day.reserved += (hours_per_day / 2.0).min(day.capacity - day.reserved);
        }
    }
}

/// Keeps free, on each day, the share of the work a quick match did not
/// recognise: as much per line as each task it did.
pub fn reserve_unmatched(
    analysis: &ReportAnalysis,
    days: &mut [DayCapacity],
    fixed: &[FixedEntry],
) {
    for day in days {
        let unknown = analysis
            .unmatched
            .iter()
            .filter(|u| u.date == day.date)
            .count() as f64;
        if unknown == 0.0 {
            continue;
        }
        let known = analysis
            .tasks
            .iter()
            .filter(|t| t.days.iter().any(|x| x.date == day.date))
            .count() as f64;
        let free = (day.capacity - day.reserved - fixed_on(fixed, day.date)).max(0.0);
        // Rounded up: an hour too few can be added, one too many cannot be deleted.
        let share = (free * unknown / (known + unknown) / STEP).ceil() * STEP;
        day.reserved += share.min(free);
    }
}

/// Splits each day's free hours across the report tasks done that day,
/// after the recurring work (`fixed`) planned for it and the part kept free.
pub fn plan(
    analysis: &ReportAnalysis,
    days: &[DayCapacity],
    fixed: &[FixedEntry],
    excluded: &[String],
) -> Vec<DayPlan> {
    let free = |d: &DayCapacity| (d.capacity - d.reserved - fixed_on(fixed, d.date)).max(0.0);
    let capacity: BTreeMap<NaiveDate, f64> = days
        .iter()
        .filter(|d| d.workday)
        .map(|d| (d.date, free(d)))
        .collect();
    let demands = analysis.demands(excluded);
    let allocations = planner::allocate(&capacity, &demands, STEP);

    days.iter()
        .map(|d| {
            let mine: Vec<Allocation> = allocations
                .iter()
                .filter(|a| a.date == d.date)
                .cloned()
                .collect();
            let used: f64 = mine.iter().map(|a| a.hours).sum();
            let free = free(d);
            let wanted = demands.iter().any(|x| x.date == d.date);
            let mut warnings = Vec::new();
            if !d.workday && wanted {
                warnings.push("Báo cáo có việc vào ngày nghỉ; đã bỏ qua.".to_string());
            } else if d.workday && free > 0.0 && !wanted {
                warnings.push(format!(
                    "Không có việc nào trong báo cáo cho ngày này, còn trống {}h.",
                    fmt_h(free)
                ));
            } else if d.workday && free - used >= 0.25 && wanted {
                warnings.push(format!("Còn trống {}h chưa phân bổ.", fmt_h(free - used)));
            }
            DayPlan {
                date: d.date,
                capacity: d.capacity,
                existing_hours: d.existing_hours,
                leave_hours: d.leave_hours,
                allocations: mine,
                warnings,
            }
        })
        .collect()
}

fn fmt_h(h: f64) -> String {
    let s = format!("{h:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

pub struct ReportContext<'a> {
    pub today: NaiveDate,
    pub hours_per_day: f64,
    /// ISO weekday numbers, Monday = 1.
    pub workdays: &'a [u8],
    /// Markdown from `profile::to_instructions`, if discovery has run.
    pub profile: Option<&'a str>,
    /// Set when the user reports one specific calendar day.
    pub day: Option<NaiveDate>,
    /// Work the user logged before, from `memory::Memory::prompt_hint`.
    pub known_tasks: Option<&'a str>,
    /// Activities a time entry can use (id, name); empty skips the choice.
    pub activities: &'a [(u32, String)],
}

pub fn schema() -> Value {
    let date = json!({"type": "string", "pattern": "^\\d{4}-\\d{2}-\\d{2}$"});
    json!({
        "type": "object",
        "required": ["period_from", "period_to", "leave", "questions", "tasks"],
        "properties": {
            "period_from": date, "period_to": date,
            "leave": {"type": "array", "items": {
                "type": "object", "required": ["date", "hours"],
                "properties": {
                    "date": date, "hours": {"type": "number"},
                    "kind": {"type": "string", "enum": ["annual", "sick", "unpaid"]}
                }
            }},
            "questions": {"type": "array", "items": {"type": "string"}},
            "tasks": {"type": "array", "items": {
                "type": "object",
                "required": ["key", "text", "project_hint", "parent_issue_id", "parent_confidence",
                             "parent_reason", "existing_subtask_id", "subtask_subject", "comment", "activity_id",
                             "days"],
                "properties": {
                    "key": {"type": "string"},
                    "text": {"type": "string"},
                    "project_hint": {"type": "string"},
                    "parent_issue_id": {"type": ["integer", "null"]},
                    "parent_confidence": {"type": "number", "minimum": 0, "maximum": 1},
                    "parent_reason": {"type": "string"},
                    "existing_subtask_id": {"type": ["integer", "null"]},
                    "subtask_subject": {"type": "string"},
                    "comment": {"type": "string"},
                    "activity_id": {"type": ["integer", "null"]},
                    "days": {"type": "array", "items": {
                        "type": "object", "required": ["date", "weight", "source"],
                        "properties": {"date": date, "weight": {"type": "number", "minimum": 0},
                                       "source": {"type": "string", "enum": ["report", "summary", "plan"]}}
                    }}
                }
            }}
        }
    })
}

/// Chat messages pasted as "[Gửi lúc <thứ> DD/MM/YYYY HH:MM]" blocks: drops
/// messages pasted twice and puts the rest in the order they were sent, so
/// the model sees each one once and in sequence. Text without such headers,
/// and any text before the first one, is kept as is.
pub fn tidy_report(text: &str) -> String {
    const HEAD: &str = "[Gửi lúc ";
    let mut preamble = Vec::new();
    let mut blocks: Vec<(String, Vec<&str>)> = Vec::new();
    for line in text.lines() {
        if line.trim_start().starts_with(HEAD) {
            blocks.push((line.trim().to_string(), Vec::new()));
        } else if let Some((_, body)) = blocks.last_mut() {
            body.push(line);
        } else {
            preamble.push(line);
        }
    }
    if blocks.is_empty() {
        return text.trim().to_string();
    }

    let squash = |body: &[&str]| {
        body.iter()
            .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>()
    };
    let mut seen = Vec::new();
    let mut kept: Vec<(Option<chrono::NaiveDateTime>, usize, String)> = Vec::new();
    for (i, (head, body)) in blocks.iter().enumerate() {
        let key = (head.clone(), squash(body));
        if seen.contains(&key) {
            continue;
        }
        seen.push(key);
        let body = body.join("\n").trim().to_string();
        kept.push((sent_at(head), i, format!("{head}\n{body}")));
    }
    // Unparseable headers keep their place after the dated ones.
    kept.sort_by_key(|(at, i, _)| (at.is_none(), *at, *i));

    let preamble = preamble.join("\n").trim().to_string();
    let messages = kept
        .into_iter()
        .map(|(_, _, m)| m)
        .collect::<Vec<_>>()
        .join("\n\n");
    if preamble.is_empty() {
        messages
    } else {
        format!("{preamble}\n\n{messages}")
    }
}

/// "[Gửi lúc Thứ ba 27/10/2026 09:23]" → 2026-10-27 09:23.
fn sent_at(head: &str) -> Option<chrono::NaiveDateTime> {
    let words: Vec<&str> = head.trim_end_matches(']').split_whitespace().collect();
    let date = words
        .iter()
        .find_map(|w| NaiveDate::parse_from_str(w, "%d/%m/%Y").ok())?;
    let time = words
        .iter()
        .find_map(|w| chrono::NaiveTime::parse_from_str(w, "%H:%M").ok())?;
    Some(date.and_time(time))
}

pub fn prompt(report: &str, ctx: &ReportContext) -> String {
    let profile = ctx.profile.unwrap_or(
        "(Chưa phân tích cấu trúc Redmine. Hãy tự tìm hiểu nhanh qua tracker và người tạo issue.)",
    );
    format!(
        r#"You turn a Vietnamese developer's work report into Redmine time-logging data, using the `redmine` MCP tools (read-only) to find the right issues.

Today is {today} ({weekday}). Working days (ISO, Monday=1): {workdays:?}. A full day is {hpd}h.

## How this Redmine is organised
{profile}

{known}## How to read the report
The text is usually chat messages from a team group pasted together, but the wording and layout vary between people and over time. Work out what was done on which date from the meaning, not from fixed phrases. The rules below are principles; the example only shows one common habit.

Example of one team's habit (others differ):

[Gửi lúc Thứ ba 27/10/2026 09:23]
Dạ em xin gửi báo cáo công việc tuần này 27/10/2026 ạ
1. Davipharm - Salex
Chuyển kênh bán hàng
Bổ sung xem chi tiết nhân viên:
- Thông tin doanh số
- Thông tin KPI

Here "tuần này" is just habit: the single date makes it the report for 27/10; "1. …" is the project; the line ending with ":" and its "- " lines are one piece of work.

### Dates
- A date (or range) written for a report or a line is when that work was done, even if the message was sent later: people often report the next morning or catch up days later.
- A single date means that day; a range means a plan or summary for those dates. Words like "tuần này", "hôm nay" in a heading do not override a written date.
- Only when no date is written, use relative words against the send time ("[Gửi lúc …]" if present): "hôm nay" = that day, "hôm qua" = the working day before.
- If dates contradict each other or look like typos, choose the most plausible and ask in `questions`.

### Plans, summaries and daily reports
- Count each piece of work once per date. When a date has its own day-level report, that report is the record for that date.
- A weekly plan or summary never fills a date that has no day-level report: the developer may have been off that day. The app points those dates out to the user, so do not guess work for them.
- Mark where each entry of `days` comes from in `source`, and list planned and summarised dates too (the app drops them when they must not count):
  - "report": a day-level report for that date, or a line in one that names the date as worked on.
  - "summary": a text looking back at a range of dates, without saying what was done on which date.
  - "plan": work announced for a range of dates. A message for a whole week sent at its start (often the one that opens the thread, with the daily reports as replies) is a plan, even when it calls itself a report ("báo cáo").
  - When a date has more than one, use "report" over "summary" over "plan".
- Work that only appears in a plan, while the covered dates all have their own reports, was probably not done: keep its days marked "plan".
- Several reports for one date are combined; an explicit correction ("sửa lại", "cập nhật") replaces what it corrects.

### Lines and tasks
- Headers that name a customer or product group the lines under them: use them for `project_hint`.
- A line is usually one piece of work, even if it lists several things with commas. Indented or "- " lines under a line ending with ":" are usually its details (put them in `comment`). Use judgement when the layout says otherwise.
- Fix obvious typos in subtask_subject and comment.

### What is not work
- Greetings, reminders to the group, questions, chat about other topics, plans for later days, and the same message pasted twice.
- Text that does not fit the rest (no send time at the very top, a date after today or far from the other messages) is probably left over from an earlier paste: ignore it and ask in `questions`.
- Requests about attendance or timesheets for other dates are not work: add leave only if the date is in the reported period, otherwise ask in `questions`.
- Leave wording varies ("nghỉ phép", "PN", "nghỉ ốm", "PDX", "đột xuất", "không lương", "KL", "nghỉ nửa ngày", "xin nghỉ sáng mai"): map it to annual, sick or unpaid and to the date it is for.

## The same task on several days
- One piece of work is ONE task with one `key`, however many days or messages mention it (e.g. the same line reported on four days is one task with those four dates). List every date it was worked on in `days`.
- Treat lines as the same work when they differ only in wording, progress or status markers ("tiếp tục", "đang làm", "50%", "xong", "WIP"…), or share an issue number. Leave those markers out of subtask_subject and comment.
- A range on a line ("26/10 - 28/10", "T2-T4", "cả tuần") means every working date in it, with the `source` of the text the line is in.
- Different work under the same feature stays separate tasks; they may share the parent.
- An issue number in the report (e.g. #1234): use it as existing_subtask_id when it is the developer's own sub-task, otherwise as the parent.

## Finding the project and parent task
Names in a report are rarely exact: people shorten, abbreviate, drop accents, change word order, mix languages or use a nickname for a customer or product.
- Start by listing the projects once (GET /projects.json?limit=100, with offset for more) and keep the list in mind. Match each `project_hint` to it by meaning: ignore case, accents, "-", "_" and spaces; accept abbreviations, initials, a part of the name, a customer name that appears in a project's name or parent project, and small misspellings.
- A hint can fit several projects (a customer with one project per product or year). Keep every plausible candidate, not just the first, and look for the parent task in each before choosing the best fit by the work's content.
- When searching issues, try more than one keyword (the feature name, the module, a shorter stem, the words without accents) and drop `subject=~` for a plain listing of the open parents of a candidate project when the keyword finds nothing. Use `parent_id=!*` style filters only if they work; otherwise skip tasks that have a parent of their own.
- If no project fits, search issues across all projects by the feature keywords before giving up. Say in `parent_reason` which project you matched and why when the match is loose, and lower `parent_confidence` accordingly.

## What to produce
- period_from / period_to: the first and last dates the reports, plans and summaries cover (not leftovers, not dates after today).
- leave: days the report says the developer was off ("nghỉ phép", "nghỉ ốm", "off", "nghỉ nửa ngày" = {half}h). kind: "sick" for unplanned or ill ("đột xuất", "ốm", "bệnh"), "unpaid" for "không lương", otherwise "annual".
- tasks: one per distinct piece of work (not per line or per message):
  - days: every working date it was done on or planned for, with its `source`, by the rules above. Skip leave-only days. `weight` = its share of that date: 1 for a normal line, bigger only if the report says it took most of the day. When a line states its time ("2h", "nửa ngày", "cả ngày"), give every line of that date its hours as weight instead, so the date adds up to {hpd}h (e.g. "2h" plus two other lines → 2, 3, 3). Do not compute hours otherwise.
  - parent_issue_id: the BA parent task this work belongs to. Search with GET /issues.json (project_id, tracker_id, status_id=open or *, subject=~keyword, limit=100) and follow the rules above. Prefer open parents in the hinted project. null if nothing fits — never invent ids.
  - parent_confidence 0–1 and parent_reason (Vietnamese, one sentence).
  - existing_subtask_id: if the parent already has a child assigned to the current user (GET /issues.json?parent_id=…&status_id=*) that matches this work, its id; else null.
  - subtask_subject: Vietnamese sub-task title following the naming conventions, from the report line.
  - comment: short Vietnamese time-entry comment.
{activity_rule}- questions: short Vietnamese questions for anything the user should check: unclear dates, unknown project, ignored leftovers, attendance requests outside the period. Empty if none.

{day_rule}Keep it under ~60 Redmine requests. The report follows between the markers.

<report>
{report}
</report>"#,
        today = ctx.today,
        weekday = chrono::Datelike::weekday(&ctx.today),
        workdays = ctx.workdays,
        hpd = ctx.hours_per_day,
        half = ctx.hours_per_day / 2.0,
        profile = profile,
        known = ctx
            .known_tasks
            .map(|k| format!(
                "## Tasks this developer logged before\nWhen a report line is the same work as one of these, reuse its parent and sub-task without searching again (the app also applies them). Search only for work not listed.\n{k}\n\n"
            ))
            .unwrap_or_default(),
        report = report.trim(),
        activity_rule = if ctx.activities.is_empty() {
            String::new()
        } else {
            let list: Vec<String> = ctx
                .activities
                .iter()
                .map(|(id, name)| format!("{id} = {name}"))
                .collect();
            format!(
                "  - activity_id: the kind of work, chosen from exactly these Redmine activities ({}). Decide from what was done (coding, testing, meeting, analysis, review, support…); null when none clearly fits. Never invent ids.\n",
                list.join("; ")
            )
        },
        day_rule = ctx
            .day
            .map(|d| format!(
                "## This is a report for ONE day\nEvery line was done on {d} ({wd}). Set period_from = period_to = {d} and give every task exactly that one day with source \"report\". Ignore other dates mentioned.\n\n",
                wd = chrono::Datelike::weekday(&d)
            ))
            .unwrap_or_default(),
    )
}

impl ReportAnalysis {
    /// Keeps only the days the user reported on. A plan is no proof of work,
    /// so its days go; a summary of several dates counts only when there is
    /// no daily report at all. The period still covers the dropped dates up to
    /// `today`, so `missing_days` can point at them.
    pub fn keep_reported_days(&mut self, today: NaiveDate) {
        let all = || self.tasks.iter().flat_map(|t| &t.days);
        let daily = all().any(|d| d.source == DaySource::Report);
        let kept = |d: &DayWeight| match d.source {
            DaySource::Report => true,
            DaySource::Summary => !daily,
            DaySource::Plan => false,
        };
        let mut reported: Vec<NaiveDate> = all().filter(|d| kept(d)).map(|d| d.date).collect();
        reported.sort();
        reported.dedup();
        let seen: Vec<NaiveDate> = all().map(|d| d.date).filter(|d| *d <= today).collect();
        for d in seen {
            self.period_from = self.period_from.min(d);
            self.period_to = self.period_to.max(d);
        }
        self.reported = reported;

        let mut unreported = Vec::new();
        self.tasks.retain_mut(|t| {
            let had_days = !t.days.is_empty();
            t.days.retain(kept);
            let keep = !(had_days && t.days.is_empty());
            if !keep {
                unreported.push(format!("“{}”", t.text));
            }
            keep
        });
        if !unreported.is_empty() {
            self.questions.push(format!(
                "Chỉ có trong kế hoạch hoặc tổng kết tuần, không có trong báo cáo ngày nên không ghi: {}.",
                unreported.join(", ")
            ));
        }
    }

    /// Pins a single-day report to `day`, whatever dates the model chose.
    pub fn pin_to_day(&mut self, day: NaiveDate) {
        self.period_from = day;
        self.period_to = day;
        self.reported = vec![day];
        self.leave.retain(|l| l.date == day);
        for t in &mut self.tasks {
            let weight = t.days.iter().map(|d| d.weight).fold(0.0, f64::max);
            t.days = vec![DayWeight {
                date: day,
                weight: if weight > 0.0 { weight } else { 1.0 },
                source: DaySource::Report,
            }];
        }
    }
}

/// Work already logged on Redmine for a date.
#[derive(Debug, Clone, PartialEq)]
pub struct KnownWork {
    pub date: NaiveDate,
    /// Issue the hours are logged on.
    pub issue_id: Option<u32>,
    /// Parent of that issue, when known; matched with the task's title.
    pub parent_id: Option<u32>,
    pub text: String,
    pub hours: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Duplicate {
    pub date: NaiveDate,
    pub reason: String,
}

fn norm(s: &str) -> String {
    s.split_whitespace()
        .map(|w| {
            w.trim_matches(|c: char| !c.is_alphanumeric())
                .to_lowercase()
        })
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Points out work a quick match did not recognise.
pub fn unknown_question(lines: &[&str]) -> Option<String> {
    if lines.is_empty() {
        return None;
    }
    let shown: Vec<String> = lines.iter().take(5).map(|l| format!("“{l}”")).collect();
    let more = match lines.len().saturating_sub(5) {
        0 => String::new(),
        n => format!(" và {n} dòng khác"),
    };
    Some(format!(
        "Chưa nhận ra {} dòng (chưa ghi lần nào): {}{more}. Dùng Phân tích bằng AI cho các việc mới.",
        lines.len(),
        shown.join(", "),
    ))
}

/// Drops the days on which a task's work is already logged, so it
/// is not reported twice, and unknown work logged by hand. Returns, per task key, the days that were dropped.
pub fn remove_duplicates(
    analysis: &mut ReportAnalysis,
    known: &[KnownWork],
) -> BTreeMap<String, Vec<Duplicate>> {
    let mut out: BTreeMap<String, Vec<Duplicate>> = BTreeMap::new();
    for t in &mut analysis.tasks {
        let names = [norm(&t.text), norm(&t.subtask_subject), norm(&t.comment)];
        let same = |w: &KnownWork| {
            let by_issue = t.existing_subtask_id.is_some() && w.issue_id == t.existing_subtask_id;
            let by_parent = w.parent_id.is_some()
                && w.parent_id == t.parent_issue_id
                && names.contains(&norm(&w.text));
            let by_text = !w.text.trim().is_empty() && names.contains(&norm(&w.text));
            by_issue || by_parent || by_text
        };
        t.days.retain(|d| {
            let Some(w) = known.iter().find(|w| w.date == d.date && same(w)) else {
                return true;
            };
            let target = w.issue_id.map(|i| format!(" vào #{i}")).unwrap_or_default();
            let reason = format!("Đã log {}h{target} trên Redmine.", fmt_h(w.hours));
            out.entry(t.key.clone()).or_default().push(Duplicate {
                date: d.date,
                reason,
            });
            false
        });
    }
    drop_logged_unknown(analysis, known);
    out
}

/// Unknown work the user logged by hand needs no time and no question.
fn drop_logged_unknown(analysis: &mut ReportAnalysis, known: &[KnownWork]) {
    let ask = |lines: &[Unmatched]| {
        unknown_question(&lines.iter().map(|u| u.text.as_str()).collect::<Vec<_>>())
    };
    let before = ask(&analysis.unmatched);
    analysis.unmatched.retain(|u| {
        let text = key(&u.text);
        !known
            .iter()
            .any(|w| w.date == u.date && !text.is_empty() && key(&w.text) == text)
    });
    let after = ask(&analysis.unmatched);
    if before != after {
        analysis.questions.retain(|q| Some(q) != before.as_ref());
        analysis.questions.extend(after);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 10, day).unwrap()
    }

    #[test]
    fn demands_skip_excluded_tasks() {
        let task = |key: &str, days: &[u32]| ReportTask {
            key: key.into(),
            text: key.into(),
            project_hint: String::new(),
            parent_issue_id: Some(1),
            parent_confidence: 0.9,
            parent_reason: String::new(),
            existing_subtask_id: None,
            subtask_subject: key.into(),
            comment: String::new(),
            activity_id: None,
            days: days
                .iter()
                .map(|&x| DayWeight {
                    date: d(x),
                    weight: 1.0,
                    source: DaySource::Report,
                })
                .collect(),
        };
        let a = ReportAnalysis {
            period_from: d(26),
            period_to: d(30),
            leave: vec![],
            questions: vec![],
            reported: vec![],
            unmatched: vec![],
            unwritten_leave: vec![],
            tasks: vec![task("a", &[26, 27]), task("b", &[27])],
        };
        assert_eq!(a.demands(&[]).len(), 3);
        let only_a = a.demands(&["b".into()]);
        assert!(only_a.iter().all(|x| x.task == "a"));
    }

    #[test]
    fn plan_fills_free_hours_and_warns() {
        let task = |key: &str, days: &[(u32, f64)]| ReportTask {
            key: key.into(),
            text: key.into(),
            project_hint: String::new(),
            parent_issue_id: Some(1),
            parent_confidence: 0.9,
            parent_reason: String::new(),
            existing_subtask_id: None,
            subtask_subject: key.into(),
            comment: String::new(),
            activity_id: None,
            days: days
                .iter()
                .map(|&(x, w)| DayWeight {
                    date: d(x),
                    weight: w,
                    source: DaySource::Report,
                })
                .collect(),
        };
        let a = ReportAnalysis {
            period_from: d(26),
            period_to: d(28),
            leave: vec![],
            questions: vec![],
            reported: vec![],
            unmatched: vec![],
            unwritten_leave: vec![],
            tasks: vec![task("a", &[(26, 3.0), (27, 1.0)]), task("b", &[(26, 1.0)])],
        };
        let cap = |x: u32, existing: f64| DayCapacity {
            date: d(x),
            workday: true,
            existing_hours: existing,
            leave_hours: 0.0,
            capacity: 8.0 - existing,
            reserved: 0.0,
        };
        let days = vec![cap(26, 0.0), cap(27, 3.0), cap(28, 0.0)];
        let p = plan(&a, &days, &[], &[]);

        let hours = |i: usize| {
            p[i].allocations
                .iter()
                .map(|x| (x.task.as_str(), x.hours))
                .collect::<Vec<_>>()
        };
        assert_eq!(hours(0), vec![("a", 6.0), ("b", 2.0)]);
        assert_eq!(hours(1), vec![("a", 5.0)]);
        assert!(p[2].warnings[0].contains("còn trống 8h"));

        let without_b = plan(&a, &days, &[], &["b".into()]);
        assert_eq!(without_b[0].allocations.len(), 1);
        assert_eq!(without_b[0].allocations[0].hours, 8.0);

        // A 1h meeting on 26 and 0.5h stand-up on 28 come off the free hours first.
        let fixed = |x: u32, hours: f64| FixedEntry {
            id: "r".into(),
            date: d(x),
            issue_id: 9,
            label: "#9".into(),
            hours,
            activity_id: None,
            comments: String::new(),
        };
        let with_fixed = plan(&a, &days, &[fixed(26, 1.0), fixed(28, 0.5)], &[]);
        let total: f64 = with_fixed[0].allocations.iter().map(|x| x.hours).sum();
        assert_eq!(total, 7.0);
        assert!(with_fixed[2].warnings[0].contains("còn trống 7.5h"));
    }

    fn task(key: &str, text: &str, subtask: Option<u32>, days: &[u32]) -> ReportTask {
        ReportTask {
            key: key.into(),
            text: text.into(),
            project_hint: String::new(),
            parent_issue_id: Some(1),
            parent_confidence: 0.9,
            parent_reason: String::new(),
            existing_subtask_id: subtask,
            subtask_subject: text.into(),
            comment: text.into(),
            activity_id: None,
            days: days
                .iter()
                .map(|&x| DayWeight {
                    date: d(x),
                    weight: 1.0,
                    source: DaySource::Report,
                })
                .collect(),
        }
    }

    fn known(day: u32, issue: Option<u32>, parent: Option<u32>, text: &str) -> KnownWork {
        KnownWork {
            date: d(day),
            issue_id: issue,
            parent_id: parent,
            text: text.into(),
            hours: 4.0,
        }
    }

    #[test]
    fn removes_days_already_logged() {
        let mut a = ReportAnalysis {
            period_from: d(26),
            period_to: d(28),
            leave: vec![],
            questions: vec![],
            reported: vec![],
            unmatched: vec![],
            unwritten_leave: vec![],
            tasks: vec![
                task("a", "Sửa feedback công nợ", Some(4), &[26, 27]),
                task("b", "Review Module Sự kiện", None, &[27, 28]),
                task("c", "Họp sprint", None, &[28]),
            ],
        };
        let dups = remove_duplicates(
            &mut a,
            &[
                known(26, Some(4), None, "khác"),                   // same sub-task
                known(28, None, Some(1), "review module sự kiện!"), // same title under the parent
                known(28, Some(9), None, "Họp sprint"),             // same comment
                known(27, Some(99), None, "việc khác"),             // unrelated
            ],
        );
        assert_eq!(
            a.tasks[0].days.iter().map(|x| x.date).collect::<Vec<_>>(),
            vec![d(27)]
        );
        assert_eq!(
            a.tasks[1].days.iter().map(|x| x.date).collect::<Vec<_>>(),
            vec![d(27)]
        );
        assert!(a.tasks[2].days.is_empty());
        assert!(dups["a"][0].reason.contains("Đã log 4h vào #4"));
        assert!(dups["b"][0].reason.contains("trên Redmine"));
        assert_eq!(dups.len(), 3);
    }

    #[test]
    fn pin_to_day_forces_single_date() {
        let mut a = ReportAnalysis {
            period_from: d(26),
            period_to: d(30),
            leave: vec![
                LeaveDay {
                    date: d(27),
                    hours: 8.0,
                    kind: None,
                },
                LeaveDay {
                    date: d(29),
                    hours: 4.0,
                    kind: None,
                },
            ],
            questions: vec![],
            reported: vec![],
            unmatched: vec![],
            unwritten_leave: vec![],
            tasks: vec![task("a", "x", None, &[26, 27])],
        };
        a.pin_to_day(d(29));
        assert_eq!((a.period_from, a.period_to), (d(29), d(29)));
        assert_eq!(a.leave.len(), 1);
        assert_eq!(
            a.tasks[0].days,
            vec![DayWeight {
                date: d(29),
                weight: 1.0,
                source: DaySource::Report,
            }]
        );
    }

    #[test]
    fn prompt_embeds_report_and_profile() {
        let p = prompt(
            "1. Dự án ABC\nSửa feedback công nợ",
            &ReportContext {
                today: d(28),
                hours_per_day: 8.0,
                workdays: &[1, 2, 3, 4, 5],
                profile: Some("Task cha là Feature."),
                day: None,
                known_tasks: None,
                activities: &[],
            },
        );
        assert!(p.contains("Today is 2026-10-28 (Wed)"));
        assert!(!p.contains("logged before"));
        assert!(p.contains("Task cha là Feature."));
        assert!(p.contains("<report>\n1. Dự án ABC\nSửa feedback công nợ\n</report>"));
        assert!(p.contains("The same task on several days"));
        assert!(!p.contains("ONE day"));
    }

    #[test]
    fn prompt_offers_the_activities_to_choose_from() {
        let acts = [(8, "Design".to_string()), (9, "Development".to_string())];
        let p = prompt(
            "x",
            &ReportContext {
                today: NaiveDate::from_ymd_opt(2026, 10, 29).unwrap(),
                hours_per_day: 8.0,
                workdays: &[1, 2, 3, 4, 5],
                profile: None,
                day: None,
                known_tasks: None,
                activities: &acts,
            },
        );
        assert!(p.contains("8 = Design; 9 = Development"));
        assert!(!prompt_without_activities().contains("activity_id: the kind"));
    }

    fn prompt_without_activities() -> String {
        prompt(
            "x",
            &ReportContext {
                today: NaiveDate::from_ymd_opt(2026, 10, 29).unwrap(),
                hours_per_day: 8.0,
                workdays: &[1],
                profile: None,
                day: None,
                known_tasks: None,
                activities: &[],
            },
        )
    }

    #[test]
    fn prompt_lists_known_tasks_when_there_are_some() {
        let p = prompt(
            "Sửa feedback công nợ",
            &ReportContext {
                today: d(28),
                hours_per_day: 8.0,
                workdays: &[1, 2, 3, 4, 5],
                profile: None,
                day: None,
                known_tasks: Some("- “Sửa feedback công nợ” → parent #1 “Công nợ”"),
                activities: &[],
            },
        );
        assert!(p.contains("## Tasks this developer logged before"));
        assert!(p.contains("→ parent #1 “Công nợ”"));
    }

    #[test]
    fn tidy_report_drops_repeated_messages_and_orders_by_send_time() {
        let raw = "Dạ em xin gửi báo cáo công việc tuần này 02/12/2026 ạ\nImport key\n\n\
[Gửi lúc Thứ ba 27/10/2026 09:23]\nbáo cáo 27/10/2026\nChuyển kênh bán hàng\n\n\
[Gửi lúc Thứ hai 26/10/2026 09:35]\nbáo cáo (26/10/2026 - 30/10/2026)\nSửa feedback công nợ\n\n\
[Gửi lúc Thứ ba 27/10/2026 09:23]\nbáo cáo  27/10/2026\nChuyển kênh bán hàng   \n";
        let tidy = tidy_report(raw);
        assert_eq!(tidy.matches("[Gửi lúc").count(), 2, "{tidy}");
        assert!(tidy.starts_with("Dạ em xin gửi báo cáo công việc tuần này 02/12/2026 ạ\nImport key\n\n[Gửi lúc Thứ hai 26/10"));
        assert!(tidy.find("26/10/2026 09:35").unwrap() < tidy.find("27/10/2026 09:23").unwrap());
        assert_eq!(tidy_report("  - Sửa feedback\n"), "- Sửa feedback");
    }

    fn cap(day: u32, existing: f64, leave: f64) -> DayCapacity {
        DayCapacity {
            date: d(day),
            workday: true,
            existing_hours: existing,
            leave_hours: leave,
            capacity: 8.0 - existing - leave,
            reserved: 0.0,
        }
    }

    fn from(source: DaySource, mut t: ReportTask) -> ReportTask {
        t.days.iter_mut().for_each(|x| x.source = source);
        t
    }

    fn dates(t: &ReportTask) -> Vec<NaiveDate> {
        t.days.iter().map(|x| x.date).collect()
    }

    fn analysis(from: u32, to: u32, tasks: Vec<ReportTask>) -> ReportAnalysis {
        ReportAnalysis {
            period_from: d(from),
            period_to: d(to),
            leave: vec![],
            questions: vec![],
            reported: vec![],
            unmatched: vec![],
            unwritten_leave: vec![],
            tasks,
        }
    }

    #[test]
    fn weekly_plan_never_fills_a_day_without_a_report() {
        // Planned for the whole week, reported on 26 and 28 only.
        let mut mixed = task("a", "Sửa feedback công nợ", None, &[26, 27, 28, 29, 30]);
        for x in &mut mixed.days {
            if ![d(26), d(28)].contains(&x.date) {
                x.source = DaySource::Plan;
            }
        }
        let only_planned = from(DaySource::Plan, task("b", "Viết tài liệu", None, &[27]));
        // The model left the unreported end of the week out of the period.
        let mut a = analysis(26, 28, vec![mixed, only_planned]);
        a.keep_reported_days(d(29));

        assert_eq!(a.tasks.len(), 1);
        assert_eq!(dates(&a.tasks[0]), vec![d(26), d(28)]);
        assert_eq!(a.reported, vec![d(26), d(28)]);
        // The plan's dates stay in view, up to today, so the gap is noticed.
        assert_eq!((a.period_from, a.period_to), (d(26), d(29)));
        assert!(a.questions.join(" ").contains("Viết tài liệu"));
    }

    #[test]
    fn summary_counts_only_without_any_daily_report() {
        let summary = || from(DaySource::Summary, task("s", "Tổng kết", None, &[26, 27]));
        let mut alone = analysis(26, 27, vec![summary()]);
        alone.keep_reported_days(d(29));
        assert_eq!(dates(&alone.tasks[0]), vec![d(26), d(27)]);
        assert_eq!(alone.reported, vec![d(26), d(27)]);

        let mut mixed = analysis(26, 27, vec![summary(), task("a", "Họp", None, &[26])]);
        mixed.keep_reported_days(d(29));
        assert_eq!(mixed.tasks.len(), 1);
        assert_eq!(mixed.tasks[0].key, "a");
        assert_eq!(mixed.reported, vec![d(26)]);
    }

    #[test]
    fn missing_days_are_free_workdays_without_report_or_leave() {
        let mut a = analysis(26, 31, vec![]);
        a.reported = vec![d(26)];
        let weekend = DayCapacity {
            workday: false,
            capacity: 0.0,
            ..cap(31, 0.0, 0.0)
        };
        let days = [
            cap(26, 0.0, 0.0), // reported
            cap(27, 0.0, 0.0), // nothing at all
            cap(28, 0.0, 4.0), // half a day off, the rest unexplained
            cap(29, 0.0, 8.0), // off
            cap(30, 8.0, 0.0), // already full on Redmine
            weekend,
        ];
        assert_eq!(missing_days(&a, &days), vec![d(27), d(28)]);
    }

    #[test]
    fn prompt_asks_where_each_day_comes_from() {
        let p = prompt_without_activities();
        assert!(!p.contains("only fills dates with no day-level report"));
        assert!(p.contains("never fills a date"));
        let day = &schema()["properties"]["tasks"]["items"]["properties"]["days"]["items"];
        assert!(
            day["required"]
                .as_array()
                .unwrap()
                .contains(&json!("source"))
        );
    }

    /// Hours planned for each task on `date`.
    fn hours_on(plan: &[DayPlan], date: NaiveDate) -> Vec<f64> {
        let day = plan.iter().find(|p| p.date == date).unwrap();
        day.allocations.iter().map(|a| a.hours).collect()
    }

    #[test]
    fn fully_recognised_day_is_still_filled() {
        let a = analysis(
            28,
            28,
            vec![task("a", "A", None, &[28]), task("b", "B", None, &[28])],
        );
        let p = plan(&a, &[cap(28, 0.0, 0.0)], &[], &[]);
        assert_eq!(hours_on(&p, d(28)), vec![4.0, 4.0]);
    }

    fn unmatched(day: u32, text: &str) -> Unmatched {
        Unmatched {
            date: d(day),
            text: text.into(),
        }
    }

    fn fixed(day: u32, hours: f64) -> FixedEntry {
        FixedEntry {
            id: "daily".into(),
            date: d(day),
            issue_id: 9,
            label: "#9".into(),
            hours,
            activity_id: None,
            comments: String::new(),
        }
    }

    #[test]
    fn unknown_work_keeps_its_share_free() {
        let both = [27, 28, 29];
        let mut a = analysis(
            27,
            29,
            vec![task("a", "A", None, &both), task("b", "B", None, &both)],
        );
        a.unmatched = vec![
            unmatched(28, "Mới 1"),
            unmatched(28, "Mới 2"),
            unmatched(29, "Mới 1"),
        ];
        let mut days = [cap(27, 0.0, 0.0), cap(28, 0.0, 0.0), cap(29, 0.0, 0.0)];
        reserve_unmatched(&a, &mut days, &[]);
        assert_eq!(days.each_ref().map(|d| d.reserved), [0.0, 4.0, 3.0]);

        let p = plan(&a, &days, &[], &[]);
        assert_eq!(hours_on(&p, d(27)), vec![4.0, 4.0]);
        assert_eq!(hours_on(&p, d(28)), vec![2.0, 2.0]);
        assert_eq!(hours_on(&p, d(29)), vec![2.5, 2.5]);
        // Unticking a task does not hand out the free part.
        let p = plan(&a, &days, &[], &["a".into()]);
        assert_eq!(hours_on(&p, d(28)), vec![4.0]);
    }

    #[test]
    fn reserved_time_comes_after_logged_and_recurring() {
        let mut a = analysis(27, 29, vec![task("a", "A", None, &[27, 28])]);
        a.unmatched = vec![unmatched(27, "Mới"), unmatched(29, "Mới")];
        a.unmatched
            .extend((0..40).map(|i| unmatched(28, &format!("Mới {i}"))));
        let mut days = [cap(27, 3.0, 0.0), cap(28, 0.0, 0.0), cap(29, 0.0, 0.0)];
        let fixed = [fixed(27, 1.0), fixed(29, 0.5)];
        reserve_unmatched(&a, &mut days, &fixed);
        // 8h − 3h logged − 1h recurring, shared by two; a day of 41 lines; a day with unknown work only.
        assert_eq!(days.each_ref().map(|d| d.reserved), [2.0, 8.0, 7.5]);

        let p = plan(&a, &days, &fixed, &[]);
        assert_eq!(hours_on(&p, d(27)), vec![2.0]);
        assert_eq!(p[1].allocations.iter().map(|a| a.hours).sum::<f64>(), 0.0);
    }

    #[test]
    fn leave_not_written_keeps_half_a_day_free() {
        let mut a = analysis(26, 28, vec![task("a", "A", None, &[26, 27, 28])]);
        a.unwritten_leave = vec![
            unmatched(26, "nghỉ sáng"),
            unmatched(27, "nghỉ sáng"),
            unmatched(28, "nghỉ sáng"),
        ];
        a.unmatched = vec![unmatched(27, "Mới")];
        let mut days = [cap(26, 0.0, 0.0), cap(27, 0.0, 0.0), cap(28, 6.0, 0.0)];
        reserve_leave(&a, &mut days, 8.0);
        reserve_unmatched(&a, &mut days, &[]);
        // Leave only; leave, then unknown work's half of the rest; less than half a day left.
        assert_eq!(days.each_ref().map(|d| d.reserved), [4.0, 6.0, 2.0]);
        let p = plan(&a, &days, &[], &[]);
        assert_eq!(hours_on(&p, d(26)), vec![4.0]);
        assert_eq!(hours_on(&p, d(27)), vec![2.0]);
    }

    #[test]
    fn unknown_work_already_logged_is_not_reserved() {
        let mut a = analysis(27, 28, vec![task("a", "A", None, &[27, 28])]);
        a.unmatched = vec![
            unmatched(27, "Viết tài liệu API (50%)"),
            unmatched(28, "Viết tài liệu API (50%)"),
            unmatched(28, "Dựng staging"),
        ];
        let before = ["Viết tài liệu API (50%)"; 2];
        a.questions = vec![
            "Khác".into(),
            unknown_question(&[before[0], before[1], "Dựng staging"]).unwrap(),
        ];
        let logged = |day: u32, text: &str| KnownWork {
            date: d(day),
            issue_id: Some(5),
            parent_id: None,
            text: text.into(),
            hours: 2.0,
        };
        remove_duplicates(&mut a, &[logged(28, "viết tài liệu API"), logged(28, "")]);
        assert_eq!(
            a.unmatched,
            vec![
                unmatched(27, "Viết tài liệu API (50%)"),
                unmatched(28, "Dựng staging")
            ]
        );
        let left = unknown_question(&["Viết tài liệu API (50%)", "Dựng staging"]).unwrap();
        assert_eq!(a.questions, vec!["Khác".to_string(), left]);

        // Nothing unknown is left: nothing to ask.
        remove_duplicates(
            &mut a,
            &[logged(27, "Viết tài liệu API"), logged(28, "Dựng staging")],
        );
        assert!(a.unmatched.is_empty());
        assert_eq!(a.questions, vec!["Khác".to_string()]);
    }
}
