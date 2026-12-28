# TDD log

Written by `scripts/tdd`; do not edit by hand.

| Task | Step | Time (UTC) | Command | Result |
|---|---|---|---|---|
| T006 | RED | 2026-12-28 09:07 | `@e2e --test-name-pattern 'quick match leaves the time of unknown' tests/e2e/quick-match.test.mjs` | 0 passed, 1 failed |
| T009 | RED | 2026-12-28 09:07 | `@rust -p ai-bridge unknown_lines_are_kept` | 0 passed, 1 failed |
| T010 | RED | 2026-12-28 09:07 | `@rust -p ai-bridge day_with_unknown_lines` | 0 passed, 1 failed |
| T008 | RED | 2026-12-28 09:07 | `@e2e --test-name-pattern 'filling the short days' tests/e2e/quick-match.test.mjs` | 0 passed, 1 failed |
| T007 | RED | 2026-12-28 09:07 | `@e2e --test-name-pattern 'the user completes' tests/e2e/quick-match.test.mjs` | 0 passed, 1 failed |
| T009 | GREEN | 2026-12-28 09:08 | `@rust -p ai-bridge unknown_lines_are_kept` | 1 passed, 0 failed |
| T010 | GREEN | 2026-12-28 09:08 | `@rust -p ai-bridge day_with_unknown_lines` | 1 passed, 0 failed |
| T013 | RED | 2026-12-28 09:08 | `@rust -p ai-bridge unknown_work_keeps_its_share_free` | 0 passed, 1 failed |
| T014 | RED | 2026-12-28 09:08 | `@rust -p ai-bridge reserved_time_comes_after` | 0 passed, 1 failed |
| T013 | GREEN | 2026-12-28 09:08 | `@rust -p ai-bridge unknown_work_keeps_its_share_free` | 1 passed, 0 failed |
| T014 | GREEN | 2026-12-28 09:08 | `@rust -p ai-bridge reserved_time_comes_after` | 1 passed, 0 failed |
| T016 | RED | 2026-12-28 09:09 | `@rust -p redmine-logtime quick_view_reserves` | 0 passed, 1 failed |
| T018 | RED | 2026-12-28 09:09 | `@rust -p redmine-logtime an_ai_analysis_reserves` | 0 passed, 1 failed |
| T019 | RED | 2026-12-28 09:09 | `@web --test-name-pattern 'the note names' tests/unmatched.test.mjs` | 0 passed, 1 failed |
| T019 | GREEN | 2026-12-28 09:09 | `@web --test-name-pattern 'the note names' tests/unmatched.test.mjs` | 1 passed, 0 failed |
| T016 | GREEN | 2026-12-28 09:10 | `@rust -p redmine-logtime quick_view_reserves` | 1 passed, 0 failed |
| T018 | GREEN | 2026-12-28 09:10 | `@rust -p redmine-logtime an_ai_analysis_reserves` | 1 passed, 0 failed |
| T028 | RED | 2026-12-28 09:10 | `@web --test-name-pattern 'day of leave only' tests/missing.test.mjs` | 0 passed, 1 failed |
| T029 | RED | 2026-12-28 09:10 | `@web --test-name-pattern 'leave form' tests/unmatched.test.mjs` | 0 passed, 1 failed |
| T006 | GREEN | 2026-12-28 09:11 | `@e2e --test-name-pattern 'quick match leaves the time of unknown' tests/e2e/quick-match.test.mjs` | 1 passed, 0 failed |
| T008 | GREEN | 2026-12-28 09:11 | `@e2e --test-name-pattern 'filling the short days' tests/e2e/quick-match.test.mjs` | 1 passed, 0 failed |
| T007 | RED | 2026-12-28 09:11 | `@e2e --test-name-pattern 'the user completes' tests/e2e/quick-match.test.mjs` | 0 passed, 1 failed |
| T021 | RED | 2026-12-28 09:11 | `@e2e --test-name-pattern 'half a day free' tests/e2e/quick-match.test.mjs` | 0 passed, 1 failed |
| T022 | RED | 2026-12-28 09:12 | `@rust -p ai-bridge leave_line_marks` | 0 passed, 1 failed |
| T024 | RED | 2026-12-28 09:12 | `@rust -p ai-bridge leave_not_written` | 0 passed, 1 failed |
| T007 | GREEN | 2026-12-28 09:12 | `@e2e --test-name-pattern 'the user completes' tests/e2e/quick-match.test.mjs` | 1 passed, 0 failed |
| T022 | GREEN | 2026-12-28 09:13 | `@rust -p ai-bridge leave_line_marks` | 1 passed, 0 failed |
| T024 | GREEN | 2026-12-28 09:13 | `@rust -p ai-bridge leave_not_written` | 1 passed, 0 failed |
| T026 | RED | 2026-12-28 09:14 | `@rust -p redmine-logtime leave_on_redmine` | 0 passed, 1 failed |
| T028 | GREEN | 2026-12-28 09:15 | `@web --test-name-pattern 'day of leave only' tests/missing.test.mjs` | 1 passed, 0 failed |
| T029 | GREEN | 2026-12-28 09:15 | `@web --test-name-pattern 'leave form' tests/unmatched.test.mjs` | 1 passed, 0 failed |
| T021 | GREEN | 2026-12-28 09:15 | `@e2e --test-name-pattern 'half a day free' tests/e2e/quick-match.test.mjs` | 1 passed, 0 failed |
| T026 | GREEN | 2026-12-28 09:16 | `@rust -p redmine-logtime leave_on_redmine` | 1 passed, 0 failed |
| T036 | RED | 2026-12-28 09:27 | `@rust -p ai-bridge unknown_work_already_logged` | 0 passed, 1 failed |
| T036 | GREEN | 2026-12-28 09:27 | `@rust -p ai-bridge unknown_work_already_logged` | 1 passed, 0 failed |
