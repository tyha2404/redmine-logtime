# Repository Guidelines

## Project Structure & Module Organization

Redmine Logtime is a Rust workspace with a native GPUI interface. The older Tauri 2 + React app (`src/`, `src-tauri/`, `tests/`) stays only until the GPUI app has been checked by hand (FR-019 in `specs/002-gpui-native-ui/`); put new work in the crates below.

- `crates/logtime-app/`: the GPUI app: pages, dialogs, menus, tray, notifications, and the UI tests (`src/*_ui_tests.rs`).
- `crates/logtime-service/`: everything the interface asks for (`Service`): calendar, report analysis and drafts, writes, leave, settings, in-app updates. No GPUI here.
- `crates/logtime-config/`: settings file, OS keychain, paths, log.
- `packaging/`: Info.plist, `.desktop` file, licences and icons for `scripts/package-macos.sh` and `scripts/package-deb.sh`.

- `src/`: React pages, shared components, hooks (`useAiRun.ts`, `useModal.ts`), API bridge, mock data, and CSS.
- `src-tauri/`: desktop commands, application state, credentials (OS keychain with file fallback), tray and end-of-day reminder, in-app updater, logging, and Tauri configuration.
- `crates/google-chat/`: read-only Google Chat client and OAuth sign-in.
- `crates/redmine-client/`: Redmine REST client.
- `crates/logtime-core/`: settings, calendar, leave, recurring work, and planning logic.
- `crates/logtime-engine/`: SQLite-backed write batches (new entries and issue renames), retry, deduplication, and undo.
- `crates/ai-bridge/`: CLI agent integration (Claude Code, Antigravity CLI `agy`, opencode), report analysis, and remembered task choices (`memory.rs`, also used by the no-AI quick match).
- `docker/`: local Redmine and seed data; `scripts/`: installation and releases; `docs/`: development notes and screenshots.

## Build, Test, and Development Commands

Use Node 22 (matching CI), stable Rust, and the platform dependencies in [docs/development.md](docs/development.md). Install Node dependencies with `npm ci`.

- `cargo run -p logtime-app`: launch the app. Set `REDMINE_LOGTIME_HOME` to keep its settings and data apart from the installed app.
- `cargo test -p logtime-app`: UI tests; they click and type in a test window against fake Redmine, Google and agents.
- `cargo test -p logtime-service --features redmine-it`: tests on Docker Redmine (`scripts/redmine-test.sh` starts it).
- `scripts/tdd gate`: every test, linter and standard check.
- `make dev`: launch the old Tauri app with hot reload.
- `make mock`: run the browser UI with sample data at `http://localhost:1430/?page=calendar`.
- `make test`: run Rust workspace tests, TypeScript type checking and the frontend logic tests.
- `make fmt`: format Rust and frontend code (`make fmt-check` to check only).
- `npm run build`: type-check and build frontend assets.
- `make build`: build the desktop app without installing it.
- `cargo test -p logtime-engine`: run tests for one crate.

## Coding Style & Naming Conventions

Match existing code: TypeScript uses two-space indentation, double quotes, and semicolons; Rust uses four-space indentation and standard rustfmt conventions. Use PascalCase for React component files, `useCamelCase` for hooks, and snake_case for Rust modules and functions. Keep filenames in English. TypeScript strict checking is enabled. Format with `make fmt` (rustfmt defaults for Rust, Prettier with `printWidth` 120 for `src/`); `make fmt-check` only checks. Clippy must pass with `-D warnings`.

## Testing Guidelines

Rust tests use inline `mod tests` modules, `#[test]`, `#[tokio::test]`, and Wiremock. Name tests after behavior, such as `unauthorized_maps_to_error`. Cover changed planning, persistence, and API behavior. Frontend logic without React is tested with `node --test` in `tests/*.test.mjs`; the modules under test may only use `import type`. The user's path is tested with `playwright-core` in `tests/e2e/*.test.mjs`, on the mock UI in the installed Google Chrome (`node --test tests/e2e/*.test.mjs`). No coverage threshold is configured. Run `make test`; inspect UI changes with `make mock`.

## Commit & Pull Request Guidelines

Follow the history's Conventional Commit prefixes: `feat:`, `fix:`, `docs:`, and `chore:`. Keep subjects concise and imperative. PRs should describe behavior changes, link relevant issues, report validation, and include screenshots for UI changes.

## Security & Configuration

Never commit API keys or credentials. Test writes against Docker Redmine, following `docs/development.md`; its seed does not cover the full monthly leave workflow. Preserve explicit user review before Redmine writes and the read-only access of the AI and Google Chat integrations. Logged time entries are never edited or deleted, except by undoing the batch that created them; only their issue can be renamed. Undo deletes created time entries, restores renamed issues' names, and retains subtasks.

## Documentation

Keep [README.md](README.md) concise and in Vietnamese for macOS/Ubuntu users. Keep contributor setup and release steps in `docs/development.md`. Verify commands against scripts and button names against UI source.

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
