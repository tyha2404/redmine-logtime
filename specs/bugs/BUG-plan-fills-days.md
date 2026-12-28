# TDD log

Written by `scripts/tdd`; do not edit by hand.

| Task | Step | Time (UTC) | Command | Result |
|---|---|---|---|---|
| BUG-plan-fills-days | RED | 2026-12-28 07:59 | `@rust -p ai-bridge weekly_plan_never_fills_a_day_without_a_report` | 0 passed, 1 failed |
| BUG-plan-fills-days | RED | 2026-12-28 07:59 | `@rust -p ai-bridge summary_counts_only_without_any_daily_report` | 0 passed, 1 failed |
| BUG-plan-fills-days | RED | 2026-12-28 07:59 | `@rust -p ai-bridge missing_days_are_free_workdays_without_report_or_leave` | 0 passed, 1 failed |
| BUG-plan-fills-days | RED | 2026-12-28 07:59 | `@rust -p ai-bridge prompt_asks_where_each_day_comes_from` | 0 passed, 1 failed |
| BUG-plan-fills-days | RED | 2026-12-28 07:59 | `@rust -p ai-bridge quick_analysis_knows_reported_days_without_a_match` | 0 passed, 1 failed |
| BUG-plan-fills-days | GREEN | 2026-12-28 08:00 | `@rust -p ai-bridge weekly_plan_never_fills_a_day_without_a_report` | 1 passed, 0 failed |
| BUG-plan-fills-days | GREEN | 2026-12-28 08:00 | `@rust -p ai-bridge summary_counts_only_without_any_daily_report` | 1 passed, 0 failed |
| BUG-plan-fills-days | GREEN | 2026-12-28 08:00 | `@rust -p ai-bridge missing_days_are_free_workdays_without_report_or_leave` | 1 passed, 0 failed |
| BUG-plan-fills-days | GREEN | 2026-12-28 08:00 | `@rust -p ai-bridge prompt_asks_where_each_day_comes_from` | 1 passed, 0 failed |
| BUG-plan-fills-days | GREEN | 2026-12-28 08:00 | `@rust -p ai-bridge quick_analysis_knows_reported_days_without_a_match` | 1 passed, 0 failed |
