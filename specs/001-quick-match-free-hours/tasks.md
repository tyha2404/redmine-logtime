---

description: "Test-driven task list for a feature"
---

# Tasks: Khớp nhanh để trống giờ của việc chưa nhận ra

**Input**: Design documents from `/specs/001-quick-match-free-hours/`

**Prerequisites**: plan.md with its Test Strategy, spec.md, data-model.md, contracts/report-view.md

**Tests**: Required, at three levels: unit, integration and e2e. Each story starts with its e2e test, which stays red
while pairs of a smaller test and its code build the story, and turns green at the end.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies)
- **[Story]**: User story of the task (US1, US2, US3)
- **Characterize:** pins down behavior that exists already; its test passes from the start, so it has no red run.

## Phase 1: Setup

- [X] T001 Add `playwright-core` 1.66.1 to devDependencies in `package.json`, a helper that starts Vite in mock mode on a free port and opens it in the installed Chrome (1280×800, clear message when Chrome is missing) in `tests/e2e/app.mjs`, and the suite `e2e` (`node --test`, all: `tests/e2e/*.test.mjs`) to `.specify/tdd.json`; run the suite in `.github/workflows/ci.yml`

---

## Phase 2: Foundational (blocks every story)

- [X] T002 Characterize: EC8 a result saved by an older version still opens, `last_report_from_an_older_version_opens` in `src-tauri/src/ai_commands.rs` (JSON without the new fields, stored in and read back from the real SQLite `Store`)
- [X] T003 Characterize: EC2 nothing recognised is an error that points to the AI, `quick_match_with_nothing_known_points_to_the_ai` in `crates/ai-bridge/src/memory.rs`; US1/AC3 a day whose lines are all known is filled, `fully_recognised_day_is_still_filled` in `crates/ai-bridge/src/report.rs`
- [X] T004 Add the fields to the Rust types in `crates/ai-bridge/src/report.rs` and every place that builds them: `Unmatched.date`, `Unmatched.text`, `ReportAnalysis.unmatched`, `ReportAnalysis.unwritten_leave` and `DayCapacity.reserved`, each with the default given in `data-model.md`. No behavior yet; T002 and T003 stay green
- [X] T005 [P] Add the same fields, optional, to the types in `src/api.ts` as in `contracts/report-view.md`

---

## Phase 3: User Story 1 - Giờ của việc chưa nhận ra được để trống (Priority: P1) 🎯 MVP

**Goal**: Việc chưa nhận ra giữ một phần giờ ngang việc đã nhớ, và thẻ ngày nói rõ.

**Independent Test**: Khớp nhanh báo cáo có 2 việc quen, 2 việc mới cùng ngày: 2h mỗi việc quen, 4h / 8h, ghi chú 2 việc.

- [X] T006 [US1] Test (e2e): US1/AC1, US1/AC2 and US1/AC4 on the calendar's day report, `quick match leaves the time of unknown work free` in `tests/e2e/quick-match.test.mjs` (stays red until T020)
- [X] T007 [US3] Test (e2e): US3/AC1, US3/AC2 and US3/AC3 from the same result, `the user completes a day with free time` in `tests/e2e/quick-match.test.mjs` (written here because US1 already makes it pass; stays red until T020)
- [X] T008 [US1] Test (e2e): US1/AC5 through “Điền N ngày thiếu” (FR-008), `filling the short days leaves the time of unknown work free` in `tests/e2e/quick-match.test.mjs` (stays red until T020)
- [X] T009 [US1] Test (unit): EC4 the unknown lines are kept by day, each once, `unknown_lines_are_kept_by_day_once` in `crates/ai-bridge/src/memory.rs`
- [X] T010 [US1] Test (unit): EC1 a day with unknown lines only is part of the period, `day_with_unknown_lines_only_is_in_the_period` in `crates/ai-bridge/src/memory.rs`
- [X] T011 [US1] Fill `ReportAnalysis.unmatched` (rules in `data-model.md`) and widen the period in `quick_analysis` in `crates/ai-bridge/src/memory.rs` (makes T009 and T010 pass)
- [X] T012 [US1] Characterize: EC3 an unknown line without a date is only a question, `unknown_line_without_a_date_is_only_a_question` in `crates/ai-bridge/src/memory.rs`
- [X] T013 [US1] Test (unit): US1/AC1, US1/AC4 and US1/AC5 as a table of days, with rounding up, `unknown_work_keeps_its_share_free` in `crates/ai-bridge/src/report.rs`
- [X] T014 [US1] Test (unit): EC5 and EC6 logged time and recurring work come off first, and never more than the day has is reserved, `reserved_time_comes_after_logged_and_recurring` in `crates/ai-bridge/src/report.rs`
- [X] T015 [US1] Implement the rules of `DayCapacity.reserved` in `data-model.md` for unknown work, and take it off in `plan`, in `crates/ai-bridge/src/report.rs` (makes T013 and T014 pass)
- [X] T016 [US1] Test (integration): US1/AC1 the view built from a quick match carries the free time, `quick_view_reserves_unknown_work` in `src-tauri/src/ai_commands.rs` (Wiremock, added to the dev-dependencies of `src-tauri/Cargo.toml`)
- [X] T017 [US1] Reserve the time in `build_view` in `src-tauri/src/ai_commands.rs` (makes T016 pass)
- [X] T018 [US1] Test (unit): FR-009 the lists an agent returns by itself are dropped, `an_ai_analysis_reserves_nothing` in `src-tauri/src/ai_commands.rs`; then clear them after an AI analysis there
- [X] T019 [US1] Test (unit): US1/AC2 and EC6 the note counts the day's unknown lines, names five and counts the rest, `the note names the unknown lines of its day` in `tests/unmatched.test.mjs`; then implement it in `src/unmatched.ts` with the texts of `contracts/report-view.md`
- [X] T020 [US1] Show the note in `DayGroup` in `src/reportFlow.tsx`; in `src/mock.ts` match a report line by line against the mock memory, fill the new fields and take `reserved` off in `planReport` (makes T006, T007 and T008 pass)

**Checkpoint**: T006, T007 và T008 xanh.

---

## Phase 4: User Story 2 - Ngày có nghỉ phép không bị lấp đầy bằng việc (Priority: P1)

**Goal**: Dòng nghỉ phép giữ trống nửa ngày và chỉ tới Xin nghỉ.

**Independent Test**: Khớp nhanh báo cáo có 1 việc quen và “nghỉ buổi sáng”: 4h việc, 4h trống, có ghi chú.

- [X] T021 [US2] Test (e2e): US2/AC1 and US2/AC2 one known task and “nghỉ buổi sáng”, `quick match leaves half a day free for leave` in `tests/e2e/quick-match.test.mjs` (stays red until T030)
- [X] T022 [US2] Test (unit): US2/AC1, EC9 and EC10 a leave line marks its own day, not when it is about another one, `leave_line_marks_its_own_day` in `crates/ai-bridge/src/memory.rs`
- [X] T023 [US2] Fill `ReportAnalysis.unwritten_leave` (rules in `data-model.md`) in `crates/ai-bridge/src/memory.rs` (makes T022 pass)
- [X] T024 [US2] Test (unit): US2/AC1 and EC7 half a day is kept free, and unknown work shares what is left, `leave_not_written_keeps_half_a_day_free` in `crates/ai-bridge/src/report.rs`
- [X] T025 [US2] Reserve the leave per `DayCapacity.reserved` in `data-model.md`, in `crates/ai-bridge/src/report.rs` (makes T024 pass)
- [X] T026 [US2] Test (integration): US2/AC3 leave already on Redmine is not kept free again nor asked about, `leave_on_redmine_is_not_reserved_twice` in `src-tauri/src/ai_commands.rs`
- [X] T027 [US2] Drop those days and their question in `build_view` in `src-tauri/src/ai_commands.rs`, and offer recurring work only within what the leave leaves (makes T026 pass)
- [X] T028 [US2] Test (unit): EC10 recurring work on a day with leave and no work starts unticked, `recurring work on a day of leave only starts unticked` in `tests/missing.test.mjs`; then handle it in `src/missing.ts`
- [X] T029 [US2] Test (unit): US2/AC2 the note points to the leave form, `the note points to the leave form` in `tests/unmatched.test.mjs`; then add it in `src/unmatched.ts`
- [X] T030 [US2] Mark leave lines in the quick match of `src/mock.ts` (makes T021 pass)

- [X] T035 [US2] Characterize: US2/AC1 and EC5 gaps found by `scripts/tdd mutate`: what is left out today counts, `what_is_left_out_today_counts_too` in `crates/ai-bridge/src/memory.rs`; recurring work next to leave, `recurring_work_fits_in_what_the_leave_leaves`, and the days of an AI analysis, `an_ai_analysis_keeps_to_the_reported_days`, in `src-tauri/src/ai_commands.rs`

**Checkpoint**: T021 xanh, các test của US1 vẫn xanh.

---

## Phase 5: User Story 3 - Người dùng tự hoàn tất ngày còn trống (Priority: P2)

**Goal**: Gõ tay, ghi một phần hoặc chuyển sang AI đều hoạt động từ một ngày còn trống.

**Independent Test**: T007.

- [X] T031 [US3] Confirm T007 is green without code of its own; when it is not, fix `useReportFlow` in `src/reportFlow.tsx`

---

## Phase 6: Finish

- [X] T032 [P] Update `CLAUDE.md` (report flow, mock), `AGENTS.md` and `docs/development.md` (suite e2e, needs Chrome), and the Khớp nhanh text in `README.md` if it mentions how hours are split
- [X] T033 Check in the running mock: the notes at 960×620 and in the day panel, light and dark, wrap and are not cut; `&tray=quick` gives the same result (FR-008)
- [X] T034 Run `scripts/tdd gate` and fix what it reports

---

## Dependencies & Execution Order

- Setup, then Foundational, then US1, US2, US3, then Finish.
- US2 uses `reserved` and the note of US1. US3 needs US1 only.
- A task with “then” is one pair: see its test red (`scripts/tdd red`) before writing the code.

## Parallel Examples

- T004 (Rust) with T005 (`src/api.ts`).
- US1: T009–T015 (Rust) with T019 (`src/unmatched.ts`).
- US2: T022–T027 (Rust) with T028 and T029.

## Implementation Strategy

US1 là MVP: hết lỗi ghi dư giờ cho việc mới. US2 thêm nghỉ phép. US3 chỉ xác nhận đường đi tiếp.

---

## Phase 7: Convergence

- [X] T036 [US1] Test (unit): EC11 an unknown line already logged by hand that day, found by the comment of its time entry, keeps no time free and is not counted in the note, `unknown_work_already_logged_is_not_reserved` in `crates/ai-bridge/src/report.rs` per FR-001 (partial)
- [X] T037 [US1] Drop such lines from `ReportAnalysis.unmatched` (`data-model.md`) in `remove_duplicates` in `crates/ai-bridge/src/report.rs`, and take them out of the question about unknown lines (makes T036 pass) per FR-001 (partial)
- [X] T038 [US2] Characterize: US2/AC3 the reminder stays when the same leave line is on another day that is not on Redmine yet, `leave_question_stays_for_the_other_day` in `src-tauri/src/ai_commands.rs` per US2/AC3 (partial)
