# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

@AGENTS.md

Contributor setup, Docker Redmine, data locations and release steps are in `docs/development.md`.

## Commands beyond AGENTS.md

- Single Rust test: `cargo test -p ai-bridge tidy_report` (crate + test name filter).
- Mock UI: `make mock`, then open `http://localhost:1430/?page=calendar`. Other pages are `review`, `leave`, `history` and `settings`; `?setup=1` shows the first-run screen. Mock flags: `&gchat=0` (Google Chat not connected) and `&writefail=1` (the last time entry of each write fails, to exercise retry); add `&retryfail=1` to make the first retry find no connection.
- In mock, "today" is pinned to 2026-10-29 (`TODAY` in `src/mock.ts`).
- E2e tests: `node --test tests/e2e/*.test.mjs` drives the mock UI in the installed Google Chrome (`tests/e2e/app.mjs` starts Vite on a free port). The mock's quick match reads the typed report line by line (`quickMatch` in `src/mock.ts`).
- Real-Redmine examples (Docker only): `cargo run -p logtime-engine --example local_e2e` and `cargo run -p ai-bridge --example local_ai`. The second one uses the agent's quota (`AI_AGENT=agy|opencode`, `AI_MODEL` pick another).
- Real OS keychain round trip (throwaway item): `cargo test -p redmine-logtime real_keychain -- --ignored`.
- Mock flag `&needfield=1` makes Redmine refuse new sub-tasks without the custom field "Epic type".
- Mock flag `&slow=1` makes every mock answer ~15× slower, to see the loading skeletons.
- Mock flag `&memory=0` starts with no remembered tasks (Khớp nhanh then explains why it cannot match).
- Mock flag `&update=1` makes a newer, installable release (the next minor version) available, to see the update toast and dialog.
- Mock flag `&gap=1` leaves 28/10 without a report, to see the missing-report alert.
- Mock data has two recurring tasks (daily on #9, Monday meeting on #8).
- Mock flag `&tray=today|quick` fires that menu bar / tray shortcut once the app is up; `mockTray("quick")` in the console fires one any time.

## GPUI app (`crates/logtime-app`)

- `logtime-service::Service` is the only door to the data. Pages call it through `runtime::run` (a separate tokio runtime) and put the answer in a model entity; never block the UI thread.
- `src/model/` holds what outlives a page or the window (`Kept` in `model/kept.rs`: page, report, forms per day, updates). Closing the window drops the views only; `workspace` and `day_panel::restore` build them again from it.
- Commands (page, shortcut, menu, palette) are declared once in `src/menus.rs`.
- Every way out goes through `src/leaving.rs`, decided by `model/quit.rs`: the close button, Quit, the tray, a restart after an update, and on macOS the Dock and log out (`dock_quit.rs`). A running write is never cut off without asking. The write dialog's entity is held until Redmine answers, so the form it came from always learns the result.
- Colours only from `cx.theme()` or `src/theme.rs`; the theme is `assets/theme.json`.
- Motion lives in `src/motion.rs` (`enter`, `grow`, `breathe`), 260 ms at most apart from the skeletons; it follows the system's reduced-motion setting. UI tests run with it reduced, except `motion_ui_tests.rs`.
- UI tests: `Machine` builds the fakes, `Bench` clicks and reads the window by element id. Give elements an id with `test_support()`; an id on the same element as `overflow_y_scrollbar()` is not found.
- `logtime-service/tests/update.rs` runs the packaging script of this system around a dummy program to pin names and layout; updates from 0.11 depend on them (`specs/002-gpui-native-ui/contracts/compatibility.md`).

The rest of this section describes the old Tauri app; the crates it names are shared.

## Architecture

### Frontend ↔ backend

- `useAiRun(slot)` keeps each AI job in a module-level store by slot (`report`, `day:<date>`, `profile`), so leaving a page does not lose it: the page shows the run again when it comes back and `pending()` hands over the result.
- `useDraft(slot, empty)` (`src/useDraft.ts`, store in `src/drafts.ts`) does the same for what the user typed or corrected: the report flow (`report`, `day:<date>`), the day panel (`panel:<date>`) and its forms (`add:<date>`, `leave:<date>`). It lasts while the app runs, not across a restart; moving to another Redmine URL clears it.
- `src/api.ts` holds typed wrappers whose shapes mirror the Rust serde structs (snake_case). It calls `src/bridge.ts`, which sends `invoke`/`listen` to Tauri, or to `src/mock.ts` when `VITE_MOCK=1`.
- Adding or changing a command touches four places:
  - the Rust fn in `src-tauri/src/*_commands.rs`
  - `generate_handler!` in `src-tauri/src/lib.rs`
  - `src/api.ts`
  - `mockInvoke` in `src/mock.ts`
- `src-tauri/src/state.rs` (`AppState`):
  - settings JSON and the SQLite `Store`
  - credentials (`secrets.rs`, `credentials.json` 0600, which holds the Redmine API key and the Google refresh token)
  - busy flags so only one write and one AI run happen at a time
  - the in-memory Google access token

### Report → Redmine (the core flow)

1. **Input.** The user pastes reports, or imports their own Google Chat messages via `GchatImport` → `gchat_messages`.
2. **Analysis (`analyze_report`).** `ai-bridge::report::tidy_report` dedupes and orders the "[Gửi lúc …]" blocks. `prompt()` + `schema()` then go to `AgentRunner` (`runner.rs`), which runs the agent chosen in `Settings::ai_agent` (+ optional `ai_model`) with `mcp-redmine` (pinned version, `REDMINE_READ_ONLY=1`, allow-listed tools).
   - `agents.rs` holds what differs per agent: Claude (`claude -p`, native `--json-schema`), Antigravity (`agy --input-format stream-json --output-format stream-json --json-schema`, run with a throwaway, symlink-resolved HOME holding only the Redmine server, a `settings.json` whose `permissions.allow` lists just `mcp(redmine/…)` so headless runs deny everything else, and a symlink to the user's sign-in token; the API key goes in the environment, not a file), opencode (`opencode run --format json` under a temp `XDG_CONFIG_HOME` that copies only the user's provider/model settings; its stderr `stream error` aborts the run, and the session is deleted afterwards). opencode gets the schema in the prompt; the answer is the last text holding JSON.
   - Each agent gets only mcp-redmine's read tools: no shell, file or web tools, none of the user's MCP servers, plugins or extensions. Keep it that way when adding an agent.
   - The agent returns the tasks, dates, candidate parent issues, per-day weights and each task's time-entry activity (picked from the Redmine list passed in the prompt; ids outside it are dropped, then the default applies, and `exec.rs` falls back to Redmine's default activity). It never sets the hours.
   - Every entry of a task's `days` has a `source`. `ReportAnalysis::keep_reported_days` drops "plan" days always and "summary" days when there is any daily report, so a week's opening message never fills a day the user did not report on (they may have been off). Those workdays come back in `ReportView::missing` (`report::missing_days`) and `ReportResult` shows them as an alert; recurring work on them starts unticked (`src/missing.ts`).
3. **Hours (`plan_report`).** `report::plan` → `logtime-core::planner::allocate` splits each day up to `hours_per_day`, minus existing Redmine hours and leave. `remove_duplicates` drops work already logged.
   - Quick match only: `ReportAnalysis::unmatched` (work it did not recognise) and `unwritten_leave` (a leave line about its own day) keep time free. `build_view` fills `DayCapacity::reserved` once (`report::reserve_leave`: half a day, before recurring work; `reserve_unmatched`: an equal share per line, rounded up to 0.5h) and `plan` never hands it out, so unticking a task does not refill it. The day card says why (`src/unmatched.ts`), and recurring work on a day with leave only starts unticked (`src/missing.ts`). An unknown line already logged that day (same text as a time entry's comment) is dropped with its question (`remove_duplicates`). An AI analysis clears both lists (`settle_dates`).
4. **Review (`src/reportFlow.tsx`).** `useReportFlow` holds the user's edits (parent, sub-task, subject, hours, unticked entries). It re-plans when entries are unticked; the write button stays disabled while `planning`.
   - Parent and sub-task are `IssuePicker` select-with-search fields. The parent list is the report's parents, then `recent_parents` (open parents of what the user logged in the last 90 days, cached 5 minutes), plus `search_issues` for typed text; the sub-task list is `list_children` plus "Tạo task con mới".
   - `ReportResult` renders one card per day.
   - The same hook and view serve `ReportPage` (multi-day) and the calendar `DayPanel` (one day, `compact`).
5. **Write.** `buildPlan` produces a `WritePlan { subtasks, items }`. `WriteDialog` is the mandatory confirm step and then shows live progress through the `batch-progress` event.
   - `write_plan` stores a batch in SQLite (`logtime-engine::store`), and `exec::run_batch` runs its ops.
   - Failed ops stay failed until `retry_batch` (`Store::reset_failed`).
   - A new sub-task's `key` makes re-runs idempotent.
   - Writing a failed entry again in a new batch retires the old op (`logtime-engine::replace`, status `replaced`), so the history does not offer it for retry too. Entries the user changed since are named by `WritePlan::replaces` (`src/writePhase.ts`); identical ones are recognised. An `uncertain` one already on Redmine refuses the write.
   - Undo deletes created entries and gives renamed issues their old name back; sub-tasks remain.
   - Logged time is never edited or deleted (a user rule): the only change to logged work is renaming its issue. A `WritePlan` can carry `renames` (`IssueRename`, op `rename_issue`, `RedmineClient::rename_issue`, run first); `write_plan` refreshes each one's `before` from Redmine (`plan::refresh_renames`) for undo. The calendar's `DayPanel` builds one from `RenameTask` (not for leave entries).
   - `write_plan` re-validates with `logtime_engine::plan::check_plan` (hours, targets, ≤ 24h per day including Redmine's hours) before creating the batch.
   - A failure that may have reached Redmine (network, timeout, 5xx) is marked `uncertain`; `reset_failed` turns it into `running`, so the retry looks up the existing entry/sub-task before creating.
   - Required custom fields (`logtime-engine::fields`): when Redmine refuses a sub-task, the fields its message names are looked up on similar issues (`subtask_fields`; field definitions are admin-only). The parent task's value is suggested first, then its other sub-tasks', then the remembered one. The user can change it on each report row (`useReportFlow().fields`), in `WriteDialog` when it was not chosen before, or the history (`src/SubtaskFields.tsx`), then retries. Accepted values are remembered per project and tracker (kv key `subtask_fields`). Fields accepted or refused before with the same tracker, in any project, are shown, editable, in the confirm step. The choices are every value in use on issues the user can see (`custom_field_values`: filter by the field, leaving out known values, until none is new), without the values Redmine refused before (kv key `refused_field_values`); never send a value the user has not seen.
6. **Learn.** After a write, `afterWrite` sends each task's chosen parent/sub-task to `remember_tasks` (`ai-bridge::memory`, kv key `task_memory`). The memory is applied over the agent's guesses in `analyze_report`, listed in the prompt, and drives `quick_report` (“Khớp nhanh”: date headers + memory, no AI).
   - Manual add (`AddEntryForm`) and leave (`LeaveForm` + `src/leave.ts::buildLeave`) build a `WritePlan` too and go through the same dialog. There is no queue or draft.

### Other pieces

- **Desktop shell (`src-tauri/src/lib.rs`).** Plugins: log (file in the OS log dir), notification, autostart (`--hidden` starts in the tray), updater. The main window starts hidden and is shown in `setup`. With `reminder_enabled`, closing the window hides it to the tray (only if the tray exists). `reminder.rs` checks once a minute and notifies on workdays after `reminder_time` when today or the week is short.
- **Menu bar / tray (`tray.rs`).** Shows today's and the week's hours as one status line in the menu (only the icon in the bar), refreshed every 5 minutes and after writes, undo and settings changes. Its shortcuts only emit `tray-action` to the window; `App.tsx` opens the page, and "today"/"quick" go to today's `DayPanel` (quick fetches the day's messages from the remembered Google Chat group, or opens `GchatImport` for that day). It never writes.
- **Credentials (`secrets.rs`).** One JSON item in the OS keychain via `keyring`; falls back to `credentials.json` (0600) when the keychain fails, and migrates an old file into the keychain.
- **In-app update (`update_commands.rs`, `src/useUpdate.ts`).** `check_update` reads `latest.json` from the latest GitHub release (signed by `scripts/ci/sign-update.sh` and `latest-json.sh` in `release.yml` when the `TAURI_SIGNING_PRIVATE_KEY` secret is set; its notes are the tag body from `NOTES_FILE`) and keeps the found `Update`; `install_update` installs it and restarts, refusing while a write or AI run is busy. `useUpdate` (one instance in `App.tsx`) checks at start, every 6 hours and on demand (About card). An installable update shows a toast once and `UpdateDialog` from the activity bar's update item or the status bar; when the updater cannot run here, it falls back to the GitHub release list and the About card's install command.

- **Recurring work.** `Settings::recurring` (`RecurringTask`: issue, hours, ISO weekdays, paused). `build_view` adds `ReportView::recurring` (`recurring::due`: workdays, not already logged on that issue, while it fits the free hours) and `report::plan` takes them off each day's capacity first. `reportFlow` shows them as tickable rows (`rec|<id>|<date>`) and re-plans with the ticked ones; `DayPanel` offers them as one write (`src/recurring.ts`, kept in step with the Rust rule), and the calendar's "Ghi N việc lặp lại" (legend row, left of the fill action) opens `RecurringFill`: every due entry of the month shown up to today, ticked, with one switch per task, written through `WriteDialog`.
- **Fill the short days.** The calendar's "Điền N ngày thiếu" (right of the legend under the grid) sends the month's missing/partial workdays up to today to `ReportComposer` (`fill`). It fetches the remembered Google Chat group's messages sent on those days or the day after (`fillRange`, `rangeChatMessages`), replaces the report text with them and runs `quick`; days with no message are listed (`uncoveredDays`). Without a remembered group it opens `GchatImport` for that range.
- **Calendar day panel.** `month_summary` fills each entry's issue subject and parent task (`RedmineClient::issues_by_ids`, best effort), so `DayPanel` can show project › parent › task. A day with `hours >= hours_per_day` has no report, add or leave actions; its entries' tasks can still be renamed.
- **Redmine profile.** "Phân tích cấu trúc Redmine" (`discover_profile`, `ai-bridge::profile`) writes `redmine-profile.md`. It is passed to mcp-redmine as request instructions, to improve parent-task matching.
- **Leave.** Each leave type maps to a project with a monthly parent issue created by HR. The app creates one child issue per leave day and logs time on it (`leave_commands.rs`, `logtime-core::leave`, `src/leave.ts`).
- **Google Chat.**
  - Sign-in is installed-app OAuth: a loopback redirect on 127.0.0.1 with PKCE (`google-chat::oauth`).
  - Messages are filtered to the signed-in user by matching the OIDC `sub` to the sender `users/{id}`.
  - Scopes are read-only.

## Conventions not obvious from the code

- Icons are Codicons, the VS Code icon font (`@vscode/codicons`, CC BY 4.0, attributed in the README), mapped by role in `src/icons.tsx` and used as `<Icon name="…" />`; do not hand-draw SVG icons. The logo is the Redmine logo mark recoloured in the app's golds on a black tile (`BrandMark`, `src-tauri/icons/source.svg`); it is CC BY-SA 2.5 (© 2009 Martin Herr), so keep the attribution in those files and the README.
- All user-facing text (UI, errors, README) is Vietnamese. Code, comments and AGENTS/CLAUDE files are English.
- The shell is laid out like an editor (`App.tsx`): an icon-only activity bar (pages at the top; update, account and settings at the foot), the page, and a status bar (Redmine host, version, update). There is no header row; on macOS the traffic lights sit over the activity bar.
- Colours are the black and gold that Màu Phim, Rowlens and this app share (`DESIGN.md`), set by the tokens at the top of `src/styles.css`. The app is always dark. Gold (`--accent`, `--primary`) is only for selection, the main action and links; partial days are orange so they are not read as gold; keyboard focus is white. Archivo (bundled in `src/fonts/`, OFL) at 13px, weights 400 to 700, 8px radius on controls and 12px on panels, 1px dividers; section titles are 11px upper case; the calendar's day panel is a side bar flush to the right and bottom, below the header. Restyle through those tokens rather than per-component colours.
- Every page starts with `PageHeader` (`src/PageHeader.tsx`): title and description on the left, controls on the right like the editor's action bar (`nav-group` and `RefreshButton` are flat 26px items; `.nav-solo` text actions are 26px secondary buttons). Pages are full width, so headers line up. A page with a period filter puts it in the same order everywhere: `nav-group` arrows around a 148px `.period-label`/`.month-btn`, then a 72px "Hôm nay"/"Năm nay" `.nav-solo`, then `RefreshButton`; nothing optional sits in the header (the calendar's recurring and fill actions sit at the right end of the legend row under the grid). The app never opens Redmine pages; issue numbers are plain text.
- No coloured borders or accent stripes to tell items apart; use a filled badge or tinted background (e.g. the per-project hue badge on calendar entries).
- Cards, tabs and dividers are the same on every page:
  - `.card` is the one box (surface, 1px `--line` border, `--radius-m`, 16px 20px padding, 13px semibold title). Pages sit on the window background; do not wrap a whole page or form in a card, nor nest cards.
  - A grouped list (report days `.rday-group`, history `.batch`, leave months `.list-card`) is a card with a `--surface-2` head row naming the group and rows split by a single 1px line.
  - `Tabs` (`src/Tabs.tsx`, `.tabs`) is the only tab strip, for switching what a page or form shows (Settings, manual entry's "Issue có sẵn / Tạo task con"); value choices inside a form use `.segmented`.
  - Section headings (`.section-title`, `.composer-sub`) are 11px upper case. Separate areas with 1px `--line` borders, never `box-shadow` rings.
- Dialogs are native `<dialog>` elements wired through `useModal(onClose, locked)`. They close on Esc and on a backdrop click unless `locked`, e.g. while writing. On closing, focus returns to what opened them. When an action removes or disables the control in use, hand focus on with `giveFocus` (`src/focus.ts`); it never takes focus from where the user went. Popovers such as `DateRangePicker` and `IssuePicker` close on an outside `pointerdown` and on Esc.
- The report prompt in `crates/ai-bridge/src/report.rs` is an `r#"…"#` raw string: never write `"#` inside it. Keep it principle-based rather than tied to one team's report format.
- Never write to a real Redmine while testing. Use mock mode, or Docker Redmine for writes.
- README screenshots in `docs/images/` are captured from mock mode at 1280×800.

<!-- sdd-tdd:start -->
## Workflow: spec first, test first

New features and changes to what the user sees go through Spec Kit, with TDD inside it (`docs/sdd-tdd.md`):
`/speckit-specify` → `/speckit-plan` → `/speckit-tasks` → `/speckit-analyze` → `/speckit-implement` →
`/speckit-converge`. Wait for the user's review after the spec, the plan and the tasks.
`.specify/memory/constitution.md` holds the principles.

```sh
scripts/tdd suites                        # the test suites of this project (.specify/tdd.json)
scripts/tdd red   T004 [@suite] <test>    # the new test must fail (recorded in specs/<feature>/tdd.md)
scripts/tdd green T004 [@suite] <test>    # the same test must pass
scripts/tdd gate                          # red and green for every test task, linters, every suite
scripts/tdd gate --no-feature             # the same without a feature: bug fixes, refactoring, CI
scripts/tdd mutate [--since main] [@suite]  # breaks the changed lines one by one: does a test notice?
```

A feature needs unit, integration and e2e tests, unless `plan.md` gives a reason (`scripts/tdd check` enforces this).

A bug fix needs no spec: write a test that reproduces the bug, record it with `scripts/tdd red BUG-12 [@suite] <test>`, fix the
bug, then record `green` with the same id and arguments. The id is the ticket's, or a short name such as `BUG-empty-cart`. Docs,
packaging and pure styling are done directly.

The `speckit-*` skills, `scripts/tdd` and `.specify/` (except `memory/`, `project/` and `tdd.json`) are installed by `sdd-tdd`. Do
not edit them by hand: rules of this project for a step or template go into `.specify/project/`, then run `sdd-tdd init` again.
<!-- sdd-tdd:end -->

<!-- den-vang:start -->
## Desktop App Standard (den-vang)

When building or changing a desktop app in this repository, read `.den-vang/standard/index.md` first and follow the rules in `.den-vang/standard/`.

- New app: use the `den-vang-new-app` skill.
- New or changed page: use the `den-vang-new-page` skill.
- Code review: use the `den-vang-review` skill.
- Before finishing any change, run `scripts/den-vang check`.
<!-- den-vang:end -->
