# TDD log

Written by `scripts/tdd`; do not edit by hand.

| Task | Step | Time (UTC) | Command | Result |
|---|---|---|---|---|
| T008 | RED | 2026-12-29 16:19 | `@rust -p logtime-config --test settings` | 0 passed, 1 failed |
| T009 | RED | 2026-12-29 16:20 | `@rust -p logtime-config --test damaged` | 0 passed, 1 failed |
| T008 | GREEN | 2026-12-29 16:20 | `@rust -p logtime-config --test settings` | 1 passed, 0 failed |
| T009 | GREEN | 2026-12-29 16:20 | `@rust -p logtime-config --test damaged` | 1 passed, 0 failed |
| T011 | RED | 2026-12-29 16:22 | `@rust -p logtime-engine a_newer_database_is_left_alone` | 0 passed, 1 failed |
| T011 | GREEN | 2026-12-29 16:22 | `@rust -p logtime-engine a_newer_database_is_left_alone` | 1 passed, 0 failed |
| T014 | RED | 2026-12-29 16:24 | `@rust -p logtime-config a_refused_keychain_is_reported` | 0 passed, 1 failed |
| T014 | GREEN | 2026-12-29 16:25 | `@rust -p logtime-config a_refused_keychain_is_reported` | 1 passed, 0 failed |
| T016 | RED | 2026-12-29 16:25 | `@rust -p logtime-config a_damaged_ui_state_is_ignored` | 0 passed, 1 failed |
| T016 | GREEN | 2026-12-29 16:25 | `@rust -p logtime-config a_damaged_ui_state_is_ignored` | 1 passed, 0 failed |
| T018 | RED | 2026-12-29 16:26 | `@rust -p logtime-service --test logging` | 0 passed, 1 failed |
| T018 | GREEN | 2026-12-29 16:26 | `@rust -p logtime-service --test logging` | 1 passed, 0 failed |
| T020 | RED | 2026-12-29 16:27 | `@rust -p logtime-service errors_say_what_to_do_next` | 0 passed, 1 failed |
| T020 | GREEN | 2026-12-29 16:27 | `@rust -p logtime-service errors_say_what_to_do_next` | 1 passed, 0 failed |
| T022 | RED | 2026-12-29 16:30 | `@ui text_is_readable` | 0 passed, 1 failed |
| T022 | GREEN | 2026-12-29 16:30 | `@ui text_is_readable` | 1 passed, 0 failed |
| T024 | RED | 2026-12-29 16:32 | `@ui quitting_never_cuts_off_a_write` | 0 passed, 1 failed |
| T024 | GREEN | 2026-12-29 16:34 | `@ui quitting_never_cuts_off_a_write` | 1 passed, 0 failed |
| T033 | RED | 2026-12-29 16:39 | `@redmine --test connect` | 0 passed, 1 failed |
| T033 | GREEN | 2026-12-29 16:40 | `@redmine --test connect` | 1 passed, 0 failed |
| T044 | RED | 2026-12-29 16:45 | `@redmine --test month` | 0 passed, 1 failed |
| T044 | RED | 2026-12-29 16:47 | `@redmine --test month` | 0 passed, 1 failed |
| T044 | GREEN | 2026-12-29 16:47 | `@redmine --test month` | 1 passed, 0 failed |
| T030 | RED | 2026-12-29 16:52 | `@ui connect_then_see_the_month` | 0 passed, 1 failed |
| T031 | RED | 2026-12-29 16:52 | `@ui a_new_machine_starts_at_setup` | 0 passed, 1 failed |
| T031 | GREEN | 2026-12-29 17:02 | `@ui a_new_machine_starts_at_setup` | 1 passed, 0 failed |
| T035 | RED | 2026-12-29 17:03 | `@ui a_failed_connection_keeps_the_fields` | 0 passed, 1 failed |
| T039 | RED | 2026-12-29 17:03 | `@ui an_old_install_opens_on_the_calendar` | 0 passed, 1 failed |
| T041 | RED | 2026-12-29 17:05 | `@ui a_damaged_file_is_reported` | 0 passed, 1 failed |
| T046 | RED | 2026-12-29 17:05 | `@ui another_month_loads_before_it_shows` | 0 passed, 1 failed |
| T050 | RED | 2026-12-29 17:05 | `@ui jump_to_what_is_missing` | 0 passed, 1 failed |
| T051 | RED | 2026-12-29 17:05 | `@ui setup_checks_its_fields` | 0 passed, 1 failed |
| T053 | RED | 2026-12-29 17:05 | `@ui a_full_day_is_read_only` | 0 passed, 1 failed |
| T055 | RED | 2026-12-29 17:06 | `@ui refresh_and_who_am_i` | 0 passed, 1 failed |
| T048 | RED | 2026-12-29 17:06 | `@rust -p logtime-core weeks_and_the_first_short_day` | 0 passed, 1 failed |
| T048 | GREEN | 2026-12-29 17:06 | `@rust -p logtime-core weeks_and_the_first_short_day` | 1 passed, 0 failed |
| T051 | RED | 2026-12-29 17:10 | `@ui setup_checks_its_fields` | 0 passed, 1 failed |
| T051 | GREEN | 2026-12-29 17:10 | `@ui setup_checks_its_fields` | 1 passed, 0 failed |
| T030 | GREEN | 2026-12-29 17:10 | `@ui connect_then_see_the_month` | 1 passed, 0 failed |
| T035 | GREEN | 2026-12-29 17:10 | `@ui a_failed_connection_keeps_the_fields` | 1 passed, 0 failed |
| T039 | GREEN | 2026-12-29 17:10 | `@ui an_old_install_opens_on_the_calendar` | 1 passed, 0 failed |
| T041 | GREEN | 2026-12-29 17:10 | `@ui a_damaged_file_is_reported` | 1 passed, 0 failed |
| T046 | GREEN | 2026-12-29 17:10 | `@ui another_month_loads_before_it_shows` | 1 passed, 0 failed |
| T050 | GREEN | 2026-12-29 17:10 | `@ui jump_to_what_is_missing` | 1 passed, 0 failed |
| T053 | GREEN | 2026-12-29 17:10 | `@ui a_full_day_is_read_only` | 1 passed, 0 failed |
| T055 | GREEN | 2026-12-29 17:10 | `@ui refresh_and_who_am_i` | 1 passed, 0 failed |
| T030 | RED | 2026-12-29 17:14 | `@ui connect_then_see_the_month` | 0 passed, 1 failed |
| T028 | RED | 2026-12-29 17:14 | `@ui the_window_size_is_remembered` | 0 passed, 1 failed |
| T030 | GREEN | 2026-12-29 17:14 | `@ui connect_then_see_the_month` | 1 passed, 0 failed |
| T028 | GREEN | 2026-12-29 17:15 | `@ui the_window_size_is_remembered` | 1 passed, 0 failed |
| T096 | RED | 2026-12-30 12:33 | `@rust -p logtime-core short_days_and_their_messages` | 0 passed, 1 failed |
| T100 | RED | 2026-12-30 12:33 | `@rust -p logtime-core recurring_work_still_due` | 0 passed, 1 failed |
| T068 | RED | 2026-12-30 12:33 | `@rust -p logtime-core names_a_day_off_like_colleagues_do` | 0 passed, 1 failed |
| T096 | GREEN | 2026-12-30 12:35 | `@rust -p logtime-core short_days_and_their_messages` | 1 passed, 0 failed |
| T100 | GREEN | 2026-12-30 12:35 | `@rust -p logtime-core recurring_work_still_due` | 1 passed, 0 failed |
| T068 | GREEN | 2026-12-30 12:35 | `@rust -p logtime-core names_a_day_off_like_colleagues_do` | 1 passed, 0 failed |
| T074 | RED | 2026-12-30 12:39 | `@redmine --test write` | 0 passed, 1 failed |
| T074 | RED | 2026-12-30 12:39 | `@redmine --test write` | 0 passed, 1 failed |
| T074 | GREEN | 2026-12-30 12:39 | `@redmine --test write` | 1 passed, 0 failed |
| T062 | RED | 2026-12-30 12:42 | `@rust -p logtime-service --lib choices_apply_to_every_day` | 0 passed, 1 failed |
| T066 | RED | 2026-12-30 12:42 | `@rust -p logtime-service --lib a_day_never_passes_24_hours` | 0 passed, 1 failed |
| T068 | RED | 2026-12-30 12:42 | `@rust -p logtime-service --lib the_plan_lists_everything_to_create` | 0 passed, 1 failed |
| T113 | RED | 2026-12-30 12:42 | `@rust -p logtime-service --lib rewriting_replaces_the_refused_entry` | 0 passed, 1 failed |
| T119 | RED | 2026-12-30 12:42 | `@rust -p logtime-service --lib dropping_parentless_work_keeps_the_other_hours` | 0 passed, 1 failed |
| T125 | RED | 2026-12-30 12:42 | `@rust -p logtime-service --lib a_day_adds_up_its_hours` | 0 passed, 1 failed |
| T062 | GREEN | 2026-12-30 12:46 | `@rust -p logtime-service --lib choices_apply_to_every_day` | 1 passed, 0 failed |
| T066 | GREEN | 2026-12-30 12:46 | `@rust -p logtime-service --lib a_day_never_passes_24_hours` | 1 passed, 0 failed |
| T068 | GREEN | 2026-12-30 12:46 | `@rust -p logtime-service --lib the_plan_lists_everything_to_create` | 1 passed, 0 failed |
| T113 | GREEN | 2026-12-30 12:46 | `@rust -p logtime-service --lib rewriting_replaces_the_refused_entry` | 1 passed, 0 failed |
| T119 | GREEN | 2026-12-30 12:46 | `@rust -p logtime-service --lib dropping_parentless_work_keeps_the_other_hours` | 1 passed, 0 failed |
| T125 | GREEN | 2026-12-30 12:46 | `@rust -p logtime-service --lib a_day_adds_up_its_hours` | 1 passed, 0 failed |
| T058 | RED | 2026-12-30 12:50 | `@ui a_report_becomes_logtime` | 0 passed, 1 failed |
| T060 | RED | 2026-12-30 12:50 | `@ui analysis_survives_leaving_the_page` | 0 passed, 1 failed |
| T129 | RED | 2026-12-30 12:50 | `@ui the_run_log_can_be_cancelled` | 0 passed, 1 failed |
| T064 | RED | 2026-12-30 12:50 | `@ui edit_the_result_by_day` | 0 passed, 1 failed |
| T070 | RED | 2026-12-30 12:50 | `@ui nothing_is_written_before_confirming` | 0 passed, 1 failed |
| T076 | RED | 2026-12-30 12:50 | `@ui a_double_click_writes_once` | 0 passed, 1 failed |
| T078 | RED | 2026-12-30 12:51 | `@ui retry_from_the_dialog` | 0 passed, 1 failed |
| T129 | GREEN | 2026-12-30 12:54 | `@ui the_run_log_can_be_cancelled` | 1 passed, 0 failed |
| T058 | GREEN | 2026-12-30 12:58 | `@ui a_report_becomes_logtime` | 1 passed, 0 failed |
| T060 | GREEN | 2026-12-30 12:58 | `@ui analysis_survives_leaving_the_page` | 1 passed, 0 failed |
| T129 | GREEN | 2026-12-30 12:58 | `@ui the_run_log_can_be_cancelled` | 1 passed, 0 failed |
| T064 | GREEN | 2026-12-30 12:58 | `@ui edit_the_result_by_day` | 1 passed, 0 failed |
| T070 | GREEN | 2026-12-30 12:58 | `@ui nothing_is_written_before_confirming` | 1 passed, 0 failed |
| T076 | GREEN | 2026-12-30 12:58 | `@ui a_double_click_writes_once` | 1 passed, 0 failed |
| T078 | GREEN | 2026-12-30 12:58 | `@ui retry_from_the_dialog` | 1 passed, 0 failed |
| T082 | RED | 2026-12-30 13:01 | `@ui quitting_asks_while_writing` | 0 passed, 1 failed |
| T111 | RED | 2026-12-30 13:01 | `@ui a_written_report_cannot_be_written_again` | 0 passed, 1 failed |
| T082 | GREEN | 2026-12-30 13:03 | `@ui quitting_asks_while_writing` | 1 passed, 0 failed |
| T111 | GREEN | 2026-12-30 13:03 | `@ui a_written_report_cannot_be_written_again` | 1 passed, 0 failed |
| T088 | RED | 2026-12-30 13:55 | `@rust -p logtime-service --test gchat messages_are_read_only` | 0 passed, 1 failed |
| T180 | RED | 2026-12-30 13:55 | `@rust -p logtime-service --test gchat sign_in_asks_read_only` | 0 passed, 1 failed |
| T092 | RED | 2026-12-30 13:55 | `@rust -p logtime-service --test ai a_failed_agent_writes_nothing` | 0 passed, 1 failed |
| T105 | RED | 2026-12-30 13:55 | `@redmine --test fields required_fields_are_found` | 0 passed, 1 failed |
| T088 | GREEN | 2026-12-30 13:56 | `@rust -p logtime-service --test gchat messages_are_read_only` | 1 passed, 0 failed |
| T180 | GREEN | 2026-12-30 13:56 | `@rust -p logtime-service --test gchat sign_in_asks_read_only` | 1 passed, 0 failed |
| T105 | GREEN | 2026-12-30 13:56 | `@redmine --test fields required_fields_are_found` | 1 passed, 0 failed |
| T092 | GREEN | 2026-12-30 13:57 | `@rust -p logtime-service --test ai a_failed_agent_writes_nothing` | 1 passed, 0 failed |
| T072 | RED | 2026-12-30 13:57 | `@rust -p logtime-service --lib a_refused_retry_keeps_the_result` | 0 passed, 1 failed |
| T072 | GREEN | 2026-12-30 13:58 | `@rust -p logtime-service --lib a_refused_retry_keeps_the_result` | 1 passed, 0 failed |
| T131 | RED | 2026-12-30 14:00 | `@rust -p logtime-core --lib finds_without_accents_and_by_number` | 0 passed, 1 failed |
| T090 | RED | 2026-12-30 14:00 | `@rust -p logtime-service --lib messages_become_report_text_once` | 0 passed, 1 failed |
| T107 | RED | 2026-12-30 14:00 | `@rust -p logtime-service --lib a_pick_beats_the_suggestion_of_its_parent` | 0 passed, 1 failed |
| T135 | RED | 2026-12-30 14:00 | `@rust -p logtime-service --lib the_form_says_what_is_wrong` | 0 passed, 1 failed |
| T102 | RED | 2026-12-30 14:00 | `@rust -p logtime-service --lib recurring_work_is_one_write` | 0 passed, 1 failed |
| T133 | RED | 2026-12-30 14:00 | `@rust -p logtime-service --lib a_batch_reads_the_same_everywhere` | 0 passed, 1 failed |
| T090 | GREEN | 2026-12-30 14:01 | `@rust -p logtime-service --lib messages_become_report_text_once` | 1 passed, 0 failed |
| T107 | GREEN | 2026-12-30 14:01 | `@rust -p logtime-service --lib a_pick_beats_the_suggestion_of_its_parent` | 1 passed, 0 failed |
| T135 | GREEN | 2026-12-30 14:01 | `@rust -p logtime-service --lib the_form_says_what_is_wrong` | 1 passed, 0 failed |
| T102 | GREEN | 2026-12-30 14:01 | `@rust -p logtime-service --lib recurring_work_is_one_write` | 1 passed, 0 failed |
| T133 | GREEN | 2026-12-30 14:01 | `@rust -p logtime-service --lib a_batch_reads_the_same_everywhere` | 1 passed, 0 failed |
| T131 | RED | 2026-12-30 14:01 | `@rust -p logtime-core --lib finds_without_accents_and_by_number` | 0 passed, 1 failed |
| T125 | RED | 2026-12-30 14:01 | `@rust -p logtime-service --lib a_day_adds_up_its_hours` | 0 passed, 1 failed |
| T131 | GREEN | 2026-12-30 14:02 | `@rust -p logtime-core --lib finds_without_accents_and_by_number` | 1 passed, 0 failed |
| T125 | GREEN | 2026-12-30 14:02 | `@rust -p logtime-service --lib a_day_adds_up_its_hours` | 1 passed, 0 failed |
| T064 | RED | 2026-12-30 14:06 | `@ui edit_the_result_by_day` | 0 passed, 1 failed |
| T086 | RED | 2026-12-30 14:06 | `@ui quick_match_keeps_the_old_results` | 0 passed, 1 failed |
| T086 | RED | 2026-12-30 14:06 | `@ui quick_match_leaves_room_for_leave` | 0 passed, 1 failed |
| T090 | RED | 2026-12-30 14:06 | `@ui chat_messages_become_the_report` | 0 passed, 1 failed |
| T094 | RED | 2026-12-30 14:16 | `@ui input_survives_errors_and_composing` | 0 passed, 1 failed |
| T098 | RED | 2026-12-30 14:16 | `@ui filling_short_days` | 0 passed, 1 failed |
| T098 | RED | 2026-12-30 14:17 | `@ui days_without_messages_are_listed` | 0 passed, 1 failed |
| T102 | RED | 2026-12-30 14:17 | `@ui recurring_work_of_the_month` | 0 passed, 1 failed |
| T107 | RED | 2026-12-30 14:17 | `@ui log_by_hand` | 0 passed, 1 failed |
| T115 | RED | 2026-12-30 14:17 | `@ui drafts_survive_navigation` | 0 passed, 1 failed |
| T117 | RED | 2026-12-30 14:17 | `@ui pick_an_activity` | 0 passed, 1 failed |
| T119 | RED | 2026-12-30 14:17 | `@ui tick_everything_or_only_what_has_a_parent` | 0 passed, 1 failed |
| T121 | RED | 2026-12-30 14:17 | `@ui discard_keeps_the_text` | 0 passed, 1 failed |
| T123 | RED | 2026-12-30 14:17 | `@ui the_result_says_what_it_left_out` | 0 passed, 1 failed |
| T127 | RED | 2026-12-30 14:17 | `@ui the_result_explains_its_choices` | 0 passed, 1 failed |
| T129 | RED | 2026-12-30 14:17 | `@ui the_run_log_can_be_cancelled` | 0 passed, 1 failed |
| T131 | RED | 2026-12-30 14:17 | `@ui find_a_task_without_accents` | 0 passed, 1 failed |
| T133 | RED | 2026-12-30 14:17 | `@ui preview_and_no_escape_while_writing` | 0 passed, 1 failed |
| T135 | RED | 2026-12-30 14:18 | `@ui the_entry_form_says_what_is_wrong` | 0 passed, 1 failed |
| T137 | RED | 2026-12-30 14:18 | `@ui pick_messages_from_a_group` | 0 passed, 1 failed |
| T098 | RED | 2026-12-30 14:31 | `@ui filling_short_days` | 0 passed, 1 failed |
| T123 | RED | 2026-12-30 14:31 | `@ui the_result_says_what_it_left_out` | 0 passed, 1 failed |
| T133 | RED | 2026-12-30 14:31 | `@ui preview_and_no_escape_while_writing` | 0 passed, 1 failed |
| T137 | RED | 2026-12-30 14:31 | `@ui pick_messages_from_a_group` | 0 passed, 1 failed |
| T064 | GREEN | 2026-12-30 14:32 | `@ui edit_the_result_by_day` | 1 passed, 0 failed |
| T086 | GREEN | 2026-12-30 14:32 | `@ui quick_match_keeps_the_old_results` | 1 passed, 0 failed |
| T086 | GREEN | 2026-12-30 14:32 | `@ui quick_match_leaves_room_for_leave` | 1 passed, 0 failed |
| T090 | GREEN | 2026-12-30 14:32 | `@ui chat_messages_become_the_report` | 1 passed, 0 failed |
| T094 | GREEN | 2026-12-30 14:32 | `@ui input_survives_errors_and_composing` | 1 passed, 0 failed |
| T098 | GREEN | 2026-12-30 14:32 | `@ui filling_short_days` | 1 passed, 0 failed |
| T098 | GREEN | 2026-12-30 14:32 | `@ui days_without_messages_are_listed` | 1 passed, 0 failed |
| T102 | GREEN | 2026-12-30 14:32 | `@ui recurring_work_of_the_month` | 1 passed, 0 failed |
| T107 | GREEN | 2026-12-30 14:32 | `@ui log_by_hand` | 1 passed, 0 failed |
| T115 | GREEN | 2026-12-30 14:32 | `@ui drafts_survive_navigation` | 1 passed, 0 failed |
| T117 | GREEN | 2026-12-30 14:32 | `@ui pick_an_activity` | 1 passed, 0 failed |
| T119 | GREEN | 2026-12-30 14:32 | `@ui tick_everything_or_only_what_has_a_parent` | 1 passed, 0 failed |
| T121 | GREEN | 2026-12-30 14:32 | `@ui discard_keeps_the_text` | 1 passed, 0 failed |
| T123 | GREEN | 2026-12-30 14:32 | `@ui the_result_says_what_it_left_out` | 1 passed, 0 failed |
| T127 | GREEN | 2026-12-30 14:32 | `@ui the_result_explains_its_choices` | 1 passed, 0 failed |
| T129 | GREEN | 2026-12-30 14:32 | `@ui the_run_log_can_be_cancelled` | 1 passed, 0 failed |
| T131 | GREEN | 2026-12-30 14:32 | `@ui find_a_task_without_accents` | 1 passed, 0 failed |
| T133 | GREEN | 2026-12-30 14:32 | `@ui preview_and_no_escape_while_writing` | 1 passed, 0 failed |
| T135 | GREEN | 2026-12-30 14:32 | `@ui the_entry_form_says_what_is_wrong` | 1 passed, 0 failed |
| T137 | GREEN | 2026-12-30 14:32 | `@ui pick_messages_from_a_group` | 1 passed, 0 failed |
| T140 | RED | 2026-12-30 14:39 | `@ui retry_from_the_list` | 0 passed, 1 failed |
| T141 | RED | 2026-12-30 14:39 | `@ui batches_newest_first` | 0 passed, 1 failed |
| T142 | RED | 2026-12-30 14:39 | `@ui empty_places_say_what_to_do` | 0 passed, 1 failed |
| T144 | RED | 2026-12-30 14:39 | `@ui retry_and_resume` | 0 passed, 1 failed |
| T149 | RED | 2026-12-30 14:39 | `@ui only_the_name_can_change` | 0 passed, 1 failed |
| T151 | RED | 2026-12-30 14:40 | `@ui two_places_one_batch` | 0 passed, 1 failed |
| T152 | RED | 2026-12-30 14:40 | `@ui history_loads_fails_and_shows_old_states` | 0 passed, 1 failed |
| T154 | RED | 2026-12-30 14:40 | `@ui refused_fields_are_asked_before_retry` | 0 passed, 1 failed |
| T141 | RED | 2026-12-30 14:43 | `@ui batches_newest_first` | 0 passed, 1 failed |
| T144 | RED | 2026-12-30 14:43 | `@ui retry_and_resume` | 0 passed, 1 failed |
| T154 | RED | 2026-12-30 14:43 | `@ui refused_fields_are_asked_before_retry` | 0 passed, 1 failed |
| T140 | GREEN | 2026-12-30 14:43 | `@ui retry_from_the_list` | 1 passed, 0 failed |
| T141 | GREEN | 2026-12-30 14:43 | `@ui batches_newest_first` | 1 passed, 0 failed |
| T142 | GREEN | 2026-12-30 14:43 | `@ui empty_places_say_what_to_do` | 1 passed, 0 failed |
| T144 | GREEN | 2026-12-30 14:43 | `@ui retry_and_resume` | 1 passed, 0 failed |
| T149 | GREEN | 2026-12-30 14:44 | `@ui only_the_name_can_change` | 1 passed, 0 failed |
| T151 | GREEN | 2026-12-30 14:44 | `@ui two_places_one_batch` | 1 passed, 0 failed |
| T152 | GREEN | 2026-12-30 14:44 | `@ui history_loads_fails_and_shows_old_states` | 1 passed, 0 failed |
| T154 | GREEN | 2026-12-30 14:44 | `@ui refused_fields_are_asked_before_retry` | 1 passed, 0 failed |
| T158 | RED | 2026-12-30 14:44 | `@rust -p logtime-core --lib why_a_day_takes_no_leave` | 0 passed, 1 failed |
| T160 | RED | 2026-12-30 14:44 | `@rust -p logtime-core --lib balances_count_half_days` | 0 passed, 1 failed |
| T162 | RED | 2026-12-30 14:45 | `@rust -p logtime-service --test leave leave_goes_under_the_month_parent` | 0 passed, 1 failed |
| T158 | GREEN | 2026-12-30 14:45 | `@rust -p logtime-core --lib why_a_day_takes_no_leave` | 1 passed, 0 failed |
| T160 | GREEN | 2026-12-30 14:45 | `@rust -p logtime-core --lib balances_count_half_days` | 1 passed, 0 failed |
| T162 | GREEN | 2026-12-30 14:45 | `@rust -p logtime-service --test leave leave_goes_under_the_month_parent` | 1 passed, 0 failed |
| T157 | RED | 2026-12-30 14:47 | `@ui request_leave_then_see_it` | 0 passed, 1 failed |
| T164 | RED | 2026-12-30 14:47 | `@ui leave_needs_settings_and_a_confirm` | 0 passed, 1 failed |
| T166 | RED | 2026-12-30 14:47 | `@ui balances_by_year` | 0 passed, 1 failed |
| T167 | RED | 2026-12-30 14:47 | `@ui the_leave_form_shows_what_it_will_make` | 0 passed, 1 failed |
| T166 | RED | 2026-12-30 14:51 | `@ui balances_by_year` | 0 passed, 1 failed |
| T157 | GREEN | 2026-12-30 14:51 | `@ui request_leave_then_see_it` | 1 passed, 0 failed |
| T164 | GREEN | 2026-12-30 14:51 | `@ui leave_needs_settings_and_a_confirm` | 1 passed, 0 failed |
| T166 | GREEN | 2026-12-30 14:51 | `@ui balances_by_year` | 1 passed, 0 failed |
| T167 | GREEN | 2026-12-30 14:51 | `@ui the_leave_form_shows_what_it_will_make` | 1 passed, 0 failed |
| T174 | RED | 2026-12-30 14:54 | `@rust -p logtime-service --lib invalid_settings_are_refused` | 0 passed, 1 failed |
| T189 | RED | 2026-12-30 14:54 | `@rust -p logtime-service --lib holidays_and_workdays_are_checked` | 0 passed, 1 failed |
| T178 | RED | 2026-12-30 14:54 | `@rust -p logtime-service --test ai the_profile_reaches_the_prompt` | 0 passed, 1 failed |
| T195 | RED | 2026-12-30 14:54 | `@rust -p logtime-service --test ai a_rejected_key_falls_back_to_the_login` | 0 passed, 1 failed |
| T182 | RED | 2026-12-30 14:54 | `@rust -p logtime-service --test forget forgetting_is_local` | 0 passed, 1 failed |
| T174 | GREEN | 2026-12-30 14:54 | `@rust -p logtime-service --lib invalid_settings_are_refused` | 1 passed, 0 failed |
| T189 | GREEN | 2026-12-30 14:54 | `@rust -p logtime-service --lib holidays_and_workdays_are_checked` | 1 passed, 0 failed |
| T195 | GREEN | 2026-12-30 14:54 | `@rust -p logtime-service --test ai a_rejected_key_falls_back_to_the_login` | 1 passed, 0 failed |
| T182 | GREEN | 2026-12-30 14:54 | `@rust -p logtime-service --test forget forgetting_is_local` | 1 passed, 0 failed |
| T178 | GREEN | 2026-12-30 14:54 | `@rust -p logtime-service --test ai the_profile_reaches_the_prompt` | 1 passed, 0 failed |
| T180 | GREEN | 2026-12-30 14:57 | `@rust -p logtime-service --test gchat sign_in_asks_read_only` | 1 passed, 0 failed |
| T170 | RED | 2026-12-30 15:02 | `@ui settings_round_trip` | 0 passed, 1 failed |
| T171 | RED | 2026-12-30 15:02 | `@ui leaving_unsaved_settings_asks` | 0 passed, 1 failed |
| T176 | RED | 2026-12-30 15:02 | `@ui declare_recurring_work` | 0 passed, 1 failed |
| T184 | RED | 2026-12-30 15:02 | `@ui ai_and_chat_settings` | 0 passed, 1 failed |
| T186 | RED | 2026-12-30 15:02 | `@ui housekeeping_actions` | 0 passed, 1 failed |
| T187 | RED | 2026-12-30 15:02 | `@ui settings_load_and_fail` | 0 passed, 1 failed |
| T191 | RED | 2026-12-30 15:02 | `@ui discover_leave_types` | 0 passed, 1 failed |
| T193 | RED | 2026-12-30 15:02 | `@ui tools_and_suggestions` | 0 passed, 1 failed |
| T170 | RED | 2026-12-30 15:03 | `@ui settings_round_trip` | 0 passed, 1 failed |
| T171 | RED | 2026-12-30 15:03 | `@ui leaving_unsaved_settings_asks` | 0 passed, 1 failed |
| T176 | RED | 2026-12-30 15:03 | `@ui declare_recurring_work` | 0 passed, 1 failed |
| T184 | RED | 2026-12-30 15:03 | `@ui ai_and_chat_settings` | 0 passed, 1 failed |
| T186 | RED | 2026-12-30 15:03 | `@ui housekeeping_actions` | 0 passed, 1 failed |
| T187 | RED | 2026-12-30 15:03 | `@ui settings_load_and_fail` | 0 passed, 1 failed |
| T191 | RED | 2026-12-30 15:03 | `@ui discover_leave_types` | 0 passed, 1 failed |
| T193 | RED | 2026-12-30 15:03 | `@ui tools_and_suggestions` | 0 passed, 1 failed |
| T170 | GREEN | 2026-12-30 15:04 | `@ui settings_round_trip` | 1 passed, 0 failed |
| T171 | GREEN | 2026-12-30 15:04 | `@ui leaving_unsaved_settings_asks` | 1 passed, 0 failed |
| T176 | GREEN | 2026-12-30 15:04 | `@ui declare_recurring_work` | 1 passed, 0 failed |
| T184 | GREEN | 2026-12-30 15:04 | `@ui ai_and_chat_settings` | 1 passed, 0 failed |
| T186 | GREEN | 2026-12-30 15:04 | `@ui housekeeping_actions` | 1 passed, 0 failed |
| T187 | GREEN | 2026-12-30 15:04 | `@ui settings_load_and_fail` | 1 passed, 0 failed |
| T191 | GREEN | 2026-12-30 15:04 | `@ui discover_leave_types` | 1 passed, 0 failed |
| T193 | GREEN | 2026-12-30 15:04 | `@ui tools_and_suggestions` | 1 passed, 0 failed |
| T198 | RED | 2026-12-30 15:08 | `@ui keyboard_only_from_calendar_to_write` | 0 passed, 1 failed |
| T199 | RED | 2026-12-30 15:08 | `@ui every_command_is_declared_once` | 0 passed, 1 failed |
| T201 | RED | 2026-12-30 15:08 | `@ui shortcuts_reach_every_page` | 0 passed, 1 failed |
| T203 | RED | 2026-12-30 15:08 | `@ui focus_returns_after_escape` | 0 passed, 1 failed |
| T205 | RED | 2026-12-30 15:08 | `@ui everything_fits_800_by_500` | 0 passed, 1 failed |
| T207 | RED | 2026-12-30 15:08 | `@ui icons_are_named_and_long_names_cut` | 0 passed, 1 failed |
| T207 | RED | 2026-12-30 15:10 | `@ui icons_are_named_and_long_names_cut` | 0 passed, 1 failed |
| T201 | RED | 2026-12-30 15:12 | `@ui shortcuts_reach_every_page` | 0 passed, 1 failed |
| T198 | GREEN | 2026-12-30 15:12 | `@ui keyboard_only_from_calendar_to_write` | 1 passed, 0 failed |
| T199 | GREEN | 2026-12-30 15:12 | `@ui every_command_is_declared_once` | 1 passed, 0 failed |
| T201 | GREEN | 2026-12-30 15:12 | `@ui shortcuts_reach_every_page` | 1 passed, 0 failed |
| T203 | GREEN | 2026-12-30 15:12 | `@ui focus_returns_after_escape` | 1 passed, 0 failed |
| T205 | GREEN | 2026-12-30 15:12 | `@ui everything_fits_800_by_500` | 1 passed, 0 failed |
| T207 | GREEN | 2026-12-30 15:12 | `@ui icons_are_named_and_long_names_cut` | 1 passed, 0 failed |
| T207 | GREEN | 2026-12-30 15:13 | `@ui icons_are_named_and_long_names_cut` | 1 passed, 0 failed |
| T207 | RED | 2026-12-30 15:13 | `@ui icons_are_named_and_long_names_cut` | 0 passed, 1 failed |
| T207 | GREEN | 2026-12-30 15:13 | `@ui icons_are_named_and_long_names_cut` | 1 passed, 0 failed |
| T223 | RED | 2026-12-30 15:17 | `@rust -p logtime-service --test update reads_the_released_manifest` | 0 passed, 1 failed |
| T225 | RED | 2026-12-30 15:17 | `@rust -p logtime-service --test update only_a_signed_file_is_installed` | 0 passed, 1 failed |
| T223 | GREEN | 2026-12-30 15:18 | `@rust -p logtime-service --test update reads_the_released_manifest` | 1 passed, 0 failed |
| T225 | GREEN | 2026-12-30 15:18 | `@rust -p logtime-service --test update only_a_signed_file_is_installed` | 1 passed, 0 failed |
| T220 | RED | 2026-12-30 15:18 | `@rust -p logtime-service --test autostart autostart_matches_the_old_app` | 0 passed, 1 failed |
| T220 | GREEN | 2026-12-30 15:18 | `@rust -p logtime-service --test autostart autostart_matches_the_old_app` | 1 passed, 0 failed |
| T211 | RED | 2026-12-30 15:23 | `@ui remind_then_open_from_the_tray` | 0 passed, 1 failed |
| T214 | RED | 2026-12-30 15:23 | `@ui closing_hides_only_with_reminders` | 0 passed, 1 failed |
| T216 | RED | 2026-12-30 15:23 | `@ui the_tray_never_writes` | 0 passed, 1 failed |
| T218 | RED | 2026-12-30 15:23 | `@ui no_tray_means_closing_quits` | 0 passed, 1 failed |
| T235 | RED | 2026-12-30 15:23 | `@ui tray_shortcuts_respect_the_day` | 0 passed, 1 failed |
| T246 | RED | 2026-12-30 15:27 | `@ui a_write_goes_on_without_the_window` | 0 passed, 1 failed |
| T246 | GREEN | 2026-12-30 15:28 | `@ui a_write_goes_on_without_the_window` | 1 passed, 0 failed |
| T211 | GREEN | 2026-12-30 15:28 | `@ui remind_then_open_from_the_tray` | 1 passed, 0 failed |
| T214 | GREEN | 2026-12-30 15:28 | `@ui closing_hides_only_with_reminders` | 1 passed, 0 failed |
| T216 | GREEN | 2026-12-30 15:28 | `@ui the_tray_never_writes` | 1 passed, 0 failed |
| T218 | GREEN | 2026-12-30 15:28 | `@ui no_tray_means_closing_quits` | 1 passed, 0 failed |
| T235 | GREEN | 2026-12-30 15:28 | `@ui tray_shortcuts_respect_the_day` | 1 passed, 0 failed |
| T227 | RED | 2026-12-30 15:29 | `@ui a_new_version_is_announced_once` | 0 passed, 1 failed |
| T229 | RED | 2026-12-30 15:29 | `@ui an_update_waits_for_writes` | 0 passed, 1 failed |
| T231 | RED | 2026-12-30 15:29 | `@ui the_install_command_is_the_fallback` | 0 passed, 1 failed |
| T227 | GREEN | 2026-12-30 15:31 | `@ui a_new_version_is_announced_once` | 1 passed, 0 failed |
| T229 | GREEN | 2026-12-30 15:31 | `@ui an_update_waits_for_writes` | 1 passed, 0 failed |
| T231 | GREEN | 2026-12-30 15:31 | `@ui the_install_command_is_the_fallback` | 1 passed, 0 failed |
| T233 | RED | 2026-12-30 15:32 | `@rust -p logtime-service --test update release_assets_keep_their_names` | 0 passed, 1 failed |
| T233 | GREEN | 2026-12-30 15:32 | `@rust -p logtime-service --test update release_assets_keep_their_names` | 1 passed, 0 failed |
| T250 | RED | 2026-12-30 15:33 | `@ui ending_from_the_dock_asks_first` | 0 passed, 1 failed |
| T211 | RED | 2026-12-30 15:35 | `@ui remind_then_open_from_the_tray` | 0 passed, 1 failed |
| T216 | RED | 2026-12-30 15:35 | `@ui the_tray_never_writes` | 0 passed, 1 failed |
| T218 | RED | 2026-12-30 15:35 | `@ui no_tray_means_closing_quits` | 0 passed, 1 failed |
| T248 | RED | 2026-12-30 15:35 | `@ui a_write_goes_on_without_the_window` | 0 passed, 1 failed |
| T250 | RED | 2026-12-30 15:35 | `@ui ending_from_the_dock_asks_first` | 0 passed, 1 failed |
| T211 | GREEN | 2026-12-30 15:35 | `@ui remind_then_open_from_the_tray` | 1 passed, 0 failed |
| T216 | GREEN | 2026-12-30 15:35 | `@ui the_tray_never_writes` | 1 passed, 0 failed |
| T218 | GREEN | 2026-12-30 15:35 | `@ui no_tray_means_closing_quits` | 1 passed, 0 failed |
| T248 | GREEN | 2026-12-30 15:35 | `@ui a_write_goes_on_without_the_window` | 1 passed, 0 failed |
| T250 | GREEN | 2026-12-30 15:35 | `@ui ending_from_the_dock_asks_first` | 1 passed, 0 failed |
| T248 | RED | 2026-12-30 15:43 | `@ui a_write_goes_on_without_the_window` | 0 passed, 1 failed |
| T250 | RED | 2026-12-30 15:43 | `@ui ending_from_the_dock_asks_first` | 0 passed, 1 failed |
| T248 | GREEN | 2026-12-30 15:43 | `@ui a_write_goes_on_without_the_window` | 1 passed, 0 failed |
| T250 | GREEN | 2026-12-30 15:43 | `@ui ending_from_the_dock_asks_first` | 1 passed, 0 failed |
| T184 | RED | 2026-12-30 15:54 | `@ui ai_and_chat_settings` | 0 passed, 1 failed |
| T198 | RED | 2026-12-30 15:54 | `@ui keyboard_only_from_calendar_to_write` | 0 passed, 1 failed |
| T229 | RED | 2026-12-30 15:54 | `@ui an_update_waits_for_writes` | 0 passed, 1 failed |
| T184 | GREEN | 2026-12-30 15:54 | `@ui ai_and_chat_settings` | 1 passed, 0 failed |
| T198 | GREEN | 2026-12-30 15:54 | `@ui keyboard_only_from_calendar_to_write` | 1 passed, 0 failed |
| T229 | GREEN | 2026-12-30 15:54 | `@ui an_update_waits_for_writes` | 1 passed, 0 failed |
| T227 | GREEN | 2026-12-30 15:54 | `@ui a_new_version_is_announced_once` | 1 passed, 0 failed |
| T254 | RED | 2026-12-30 16:37 | `@rust -p logtime-service --lib recheck` | 0 passed, 3 failed |
| T254 | RED | 2026-12-30 16:38 | `@rust -p logtime-service --lib recheck` | 0 passed, 3 failed |
| T254 | GREEN | 2026-12-30 16:38 | `@rust -p logtime-service --lib recheck` | 3 passed, 0 failed |
| T256 | RED | 2026-12-30 16:39 | `@ui an_open_result_follows_redmine` | 0 passed, 1 failed |
| T257 | RED | 2026-12-30 16:39 | `@ui a_write_checks_redmine_first` | 0 passed, 1 failed |
| T259 | RED | 2026-12-30 16:39 | `@ui a_day_fills_with_its_hours` | 0 passed, 1 failed |
| T261 | RED | 2026-12-30 16:39 | `@ui settings_use_the_whole_page` | 0 passed, 1 failed |
| T257 | GREEN | 2026-12-30 16:40 | `@ui a_write_checks_redmine_first` | 1 passed, 0 failed |
| T259 | GREEN | 2026-12-30 16:40 | `@ui a_day_fills_with_its_hours` | 1 passed, 0 failed |
| T261 | GREEN | 2026-12-30 16:40 | `@ui settings_use_the_whole_page` | 1 passed, 0 failed |
| T256 | RED | 2026-12-30 16:41 | `@ui an_open_result_follows_redmine` | 0 passed, 1 failed |
| T256 | GREEN | 2026-12-30 16:41 | `@ui an_open_result_follows_redmine` | 1 passed, 0 failed |
| T265 | RED | 2026-12-30 16:55 | `@ui things_move_into_place` | 0 passed, 1 failed |
| T266 | RED | 2026-12-30 16:55 | `@ui a_bar_follows_its_hours` | 0 passed, 1 failed |
| T265 | GREEN | 2026-12-30 16:57 | `@ui things_move_into_place` | 1 passed, 0 failed |
| T266 | GREEN | 2026-12-30 16:57 | `@ui a_bar_follows_its_hours` | 1 passed, 0 failed |
| T268 | RED | 2026-12-30 17:14 | `@ui sections_fill_the_page` | 0 passed, 1 failed |
| T268 | RED | 2026-12-30 17:14 | `@ui sections_fill_the_page` | 0 passed, 1 failed |
| T268 | GREEN | 2026-12-30 17:15 | `@ui sections_fill_the_page` | 1 passed, 0 failed |
| T268 | RED | 2026-12-30 17:15 | `@ui sections_fill_the_page` | 0 passed, 1 failed |
| T268 | GREEN | 2026-12-30 17:15 | `@ui sections_fill_the_page` | 1 passed, 0 failed |
