# Tasks: Giao diện gốc của máy cho Redmine Logtime

**Input**: tài liệu trong `specs/002-gpui-native-ui/`

**Prerequisites**: plan.md (đã duyệt 2026-12-29), spec.md, research.md, data-model.md, contracts/, quickstart.md

**Tests**: bắt buộc, đủ ba cấp. Mỗi story mở đầu bằng e2e test, để đỏ trong lúc làm từng cặp test và code, rồi xanh ở cuối.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: làm song song được (khác file, không chờ task chưa xong)
- **[Story]**: US1 … US7
- **Test (unit|integration|e2e):** mở đầu task test; **Characterize:** ghim hành vi đã có khi chuyển code, test đạt ngay.

Viết tắt: `C/` = `crates/logtime-core/src/`, `F/` = `crates/logtime-config/src/`, `S/` = `crates/logtime-service/src/`,
`R/` = `crates/logtime-service/tests/`, `A/` = `crates/logtime-app/src/`.

**Luật khi làm**

- Không để test bị `#[ignore]`: `scripts/tdd` coi là bỏ qua. Test cần Docker nằm sau feature `redmine-it`.
- Trước `red`, thêm hàm rỗng `todo!()` để code biên dịch được; đọc lỗi để chắc test đỏ đúng lý do.
- Test UI bấm và gõ thật qua `AppBench`, không gọi hàm riêng của trang (DV-TEST-2).
- Mỗi trang đủ đang tải, trống, lỗi có **Thử lại**, có dữ liệu (DV-TEST-1); file trang dưới 600 dòng.
- Code thay cho TypeScript giữ nguyên câu chữ, tên nút và quy tắc của bản cũ.
- Test trên Redmine Docker dùng ngày và project riêng cho từng test để không đụng nhau.

---

## Phase 1: Setup

- [X] T001 Tạo nhánh `002-gpui-native-ui` từ `master` tại gốc repo, giữ nguyên thay đổi `Cargo.lock` đang có sẵn
- [X] T002 Thêm `rust-toolchain.toml` (1.100, rustfmt, clippy); trong `Cargo.toml` gốc thêm `exclude = ["vendor"]`, `[patch.crates-io] gpui-component`, profile như app mẫu; `cargo test --workspace` với `src-tauri` vẫn đạt
- [X] T003 Tạo khung `crates/logtime-config/`, `crates/logtime-service/` (feature `redmine-it`), `crates/logtime-app/` (`gpui-kit` 0.12, dev `test-support`, `wiremock`, `tempfile`)
- [X] T004 Thêm gói build của GPUI trên Ubuntu vào `.github/workflows/ci.yml` (danh sách trong `quickstart.md`) để CI của nhánh xanh trong lúc làm
- [X] T005 Trong `.specify/tdd.json`: thêm suite `ui` (`cargo test -p logtime-app`, all `ui_tests`), suite `redmine` (`cargo test -p logtime-service --features redmine-it`, all `--tests`, để không phải liệt kê từng file); suite `rust` bỏ qua `ui_tests`; thêm `scripts/den-vang check` vào `gate`
- [X] T006 Viết `scripts/redmine-test.sh` (bật Docker Redmine, chạy seed, ghi API key vào `docker/.data/api_key`) và thêm vào `docker/seed.rb` project nghỉ phép có task cha theo tháng, chạy lại được, đặt trước lệnh `exit` sớm; helper trong `R/support/mod.rs`
- [X] T007 [P] Chép `theme.json` từ app mẫu, Archivo từ `src/fonts/`, các codicon đang dùng trong `src/icons.tsx` vào `crates/logtime-app/assets/` (giữ ghi công); trỏ `design/theme-map.json` tới `crates/logtime-app/assets/theme.json`

---

## Phase 2: Foundational (chặn mọi story)

- [X] T008 Test (integration): US5/AC2 cài đặt còn nguyên sau khi mở lại, `settings_survive_reopen` trong `crates/logtime-config/tests/settings.rs`
- [X] T009 Test (integration): EC5 `settings.json` hỏng hoặc `schema` mới hơn được giữ nguyên và chặn lưu, `a_damaged_file_is_never_overwritten` trong `crates/logtime-config/tests/damaged.rs`
- [X] T010 Viết `F/paths.rs` (đúng đường dẫn trong `contracts/compatibility.md`, ghi đè được bằng biến môi trường cho test) và `F/settings.rs` (ghi file tạm rồi đổi tên; `data-model.md` `settings.json.schema`) (làm T008, T009 đạt)
- [X] T011 [P] Test (unit): EC5 `logtime.db` do bản mới hơn tạo thì không ghi, `a_newer_database_is_left_alone` trong `crates/logtime-engine/src/store.rs`
- [X] T012 [P] Kiểm `data-model.md` `logtime.db.user_version` trong `crates/logtime-engine/src/store.rs` (làm T011 đạt)
- [X] T013 Characterize: EC6 chuyển kho khoá và test của `src-tauri/src/secrets.rs` sang `F/secrets.rs`: không có keychain thì dùng file `0600`
- [X] T014 Test (unit): EC11 keychain từ chối đọc thì báo và cho thử lại, không lặng lẽ chuyển sang file, `a_refused_keychain_is_reported` trong `F/secrets.rs`
- [X] T015 Sửa `F/secrets.rs` theo `data-model.md` `credentials` (làm T014 đạt)
- [X] T016 [P] Test (unit): kích thước cửa sổ và group Google Chat được nhớ, file hỏng thì bỏ qua, `a_damaged_ui_state_is_ignored` trong `F/ui_state.rs`
- [X] T017 [P] Viết `F/ui_state.rs` theo `data-model.md` `ui-state.json.window` và `ui-state.json.gchat_space` (làm T016 đạt)
- [X] T018 Test (integration): US5/AC6 log ở đúng chỗ cũ, 2 MB giữ 3 file, không có key, token hay nội dung báo cáo, `the_log_holds_no_secret` trong `R/logging.rs`
- [X] T019 Viết `F/log.rs` bằng `tracing` và nối `log` của các crate cũ vào đó (làm T018 đạt)
- [X] T020 Test (unit): US1/AC3 lỗi sai key, mất mạng, chứng chỉ, 5xx thành câu nói việc làm tiếp, không có đường dẫn hay key, `errors_say_what_to_do_next` trong `S/message.rs`
- [X] T021 Viết `Failure { kind, message }` trong `S/message.rs` theo `contracts/service.md` (làm T020 đạt)
- [X] T022 [P] Test (unit): mọi cặp chữ và nền đạt tương phản 4,5:1, viền 3:1, `text_is_readable` trong `A/contrast.rs`
- [X] T023 [P] Viết `A/theme.rs` và `A/contrast.rs` theo app mẫu và `design/tokens.json`, thêm màu trạng thái ngày của app (làm T022 đạt)
- [X] T024 Test (unit): một hàm quyết định thoát, ẩn hay hỏi theo việc đang ghi, thay đổi chưa lưu, nhắc và khay, `quitting_never_cuts_off_a_write` trong `A/model/quit.rs`
- [X] T025 Viết `A/model/quit.rs` (làm T024 đạt)
- [X] T026 Thử trên app thật xem thoát từ Dock và đăng xuất máy có chặn được không, ghi kết quả vào `specs/002-gpui-native-ui/research.md`; không được thì dừng và xin sửa FR-020
- [X] T027 Viết `A/test_support.rs` theo app mẫu: `AppBench` (click, press, type_text), thư mục cấu hình tạm, Redmine giả `wiremock` trên 127.0.0.1, agent AI giả, địa chỉ Google giả, kho khoá trong bộ nhớ
- [X] T028 Viết khung `A/main.rs`, `A/runtime.rs`, `A/workspace.rs` (thanh tiêu đề, điều hướng dọc, nội dung, thanh trạng thái, 1280×800, tối thiểu 800×500, nhớ kích thước), `A/menus.rs` (mới có đóng cửa sổ và thoát), phần khởi động Linux theo app mẫu
- [ ] T029 Đóng gói thử app khung (`MACOSX_DEPLOYMENT_TARGET=11.0`, `packaging/macos/Info.plist`) rồi mở trên macOS của máy này và trong container Ubuntu `amd64`; không chạy thì dừng và xin sửa FR-018. macOS 11 và Ubuntu thật kiểm ở Finish. CHƯA XONG: macOS đạt (`minos 11.0`, ký ad-hoc, chạy được); Ubuntu `arm64` Wayland đạt; X11 ảo cho cửa sổ trống và `amd64` chưa thử được (research.md R2)

---

## Phase 3: User Story 1 - Kết nối lần đầu và Lịch tháng (Priority: P1) 🎯 MVP

**Goal**: mở app, kết nối (hoặc dùng lại dữ liệu bản cũ) và xem lịch tháng.

**Independent Test**: mở trên thư mục trống và trên thư mục mẫu của bản 0.11, so lịch với Redmine giả.

- [X] T030 [US1] Test (e2e): US1 kết nối rồi thấy giờ từng ngày, chọn một ngày thấy logtime của ngày đó, `connect_then_see_the_month` trong `A/setup_ui_tests.rs` (đỏ tới T057)
- [X] T031 [US1] Test (e2e): US1/AC1 chưa có cài đặt thì chỉ có màn kết nối, `a_new_machine_starts_at_setup` trong `A/setup_ui_tests.rs`
- [X] T032 [US1] Viết `A/setup.rs` và chọn màn đầu trong `A/workspace.rs` (làm T031 đạt)
- [X] T033 [US1] Test (integration): US1/AC2 kết nối đúng thì trả tên người dùng và lưu key, `connect_saves_the_key` trong `R/connect.rs`
- [X] T034 [US1] Viết đọc, lưu cài đặt, lưu key và thử kết nối trong `S/settings.rs` (làm T033 đạt)
- [X] T035 [US1] Test (e2e): US1/AC3 kết nối lỗi thì giữ chữ đã gõ, có câu hướng dẫn và thử lại, `a_failed_connection_keeps_the_fields` trong `A/setup_ui_tests.rs`
- [X] T036 [US1] Xử lý lỗi trong `A/setup.rs` (làm T035 đạt)
- [X] T037 [US1] Characterize: US1/AC4 US2/AC6 EC11 đọc được cài đặt, key, lô ghi, ghi nhớ, hồ sơ và lần phân tích của bản 0.11, `data_of_the_old_app_opens` trong `R/upgrade.rs`, dữ liệu mẫu ở `R/fixtures/v0.11/` (dữ liệu giả tự tạo, không chép từ cấu hình hay lịch sử thật của ai). Test đạt ngay vì việc mở dữ liệu đã viết ở T034
- [X] T038 [US1] Viết `S/lib.rs` mở dữ liệu có sẵn (làm T037 đạt)
- [X] T039 [US1] Test (e2e): US1/AC4 máy đã dùng bản cũ vào thẳng Lịch tháng, `an_old_install_opens_on_the_calendar` trong `A/setup_ui_tests.rs`
- [X] T040 [US1] Nối phiên đã có vào `A/model/session.rs` và `A/workspace.rs` (làm T039 đạt)
- [X] T041 [US1] Test (e2e): EC5 cài đặt hoặc lịch sử ghi bị hỏng hay do bản mới hơn tạo thì app báo rõ và không ghi đè, `a_damaged_file_is_reported` trong `A/states_ui_tests.rs`
- [X] T042 [US1] Hiện cảnh báo file hỏng và chặn lưu trong `A/model/session.rs` và `A/workspace.rs` (làm T041 đạt)
- [X] T043 [US1] Characterize: US1/AC5 trạng thái ngày đủ, thiếu, chưa log, vượt, nghỉ phép của `summarize_month` trong `C/calendar.rs`. Hành vi đã có sẵn trong `calendar.rs` và test `classifies_days`
- [X] T044 [US1] Test (integration): US1/AC6 logtime của ngày có dự án, task cha, task và giờ, `entries_carry_their_tasks` trong `R/month.rs`
- [X] T045 [US1] Chuyển `add_issue_subjects` và tóm tắt tháng từ `src-tauri/src/commands.rs` sang `S/calendar.rs` (làm T044 đạt)
- [X] T046 [US1] Test (e2e): US1/AC5 US1/AC7 đổi tháng hiện đang tải, không hiện trống, ô ngày có giờ và chữ trạng thái, `another_month_loads_before_it_shows` trong `A/calendar_ui_tests.rs`
- [X] T047 [US1] Viết lưới ngày trong `A/calendar.rs`, `A/model/calendar.rs` và khung ngày trong `A/day_panel.rs` (làm T046 đạt)
- [X] T048 [US1] Test (unit): US1/AC8 tổng theo tuần, còn thiếu và ngày thiếu đầu tiên, `weeks_and_the_first_short_day` trong `C/calendar.rs`
- [X] T049 [US1] Viết phép tổng hợp trong `C/calendar.rs` (làm T048 đạt)
- [X] T050 [US1] Test (e2e): US1/AC8 bấm số còn thiếu tới đúng ngày, chọn tháng bất kỳ, tháng và ngày chưa có logtime nói cách thêm, `jump_to_what_is_missing` trong `A/calendar_ui_tests.rs`
- [X] T051 [US1] Test (e2e): US1/AC9 ô trống được chỉ ra, địa chỉ được chuẩn hoá, có lối vào Cài đặt, `setup_checks_its_fields` trong `A/setup_ui_tests.rs`
- [X] T052 [US1] Kiểm và chuẩn hoá ô nhập trong `A/setup.rs` theo `SetupPage.tsx` (làm T051 đạt)
- [X] T053 [US1] Test (e2e): US1/AC10 ngày đủ giờ không có nút ghi, ngày nghỉ không có xin nghỉ, `a_full_day_is_read_only` trong `A/calendar_ui_tests.rs`
- [X] T054 [US1] Khoá nút theo trạng thái ngày trong `A/day_panel.rs` (làm T053 đạt)
- [X] T055 [US1] Test (e2e): US1/AC11 làm mới gọi lại Redmine, thấy máy chủ, phiên bản và chữ viết tắt tên, `refresh_and_who_am_i` trong `A/calendar_ui_tests.rs`
- [X] T056 [US1] Nút **Làm mới** trong `A/calendar.rs`, thông tin phiên trong `A/workspace.rs` (làm T055 đạt)
- [X] T057 [US1] Hoàn tất phần tổng hợp, chọn tháng và trạng thái trống trong `A/calendar.rs` (làm T030, T050 đạt)

**Checkpoint**: xem được lịch bằng dữ liệu thật của bản cũ.

---

## Phase 4: User Story 2 - Ghi logtime từ báo cáo (Priority: P1)

**Goal**: phân tích hoặc khớp nhanh, sửa, xác nhận, ghi và thử lại.

**Independent Test**: báo cáo hai ngày đi từ ô nhập tới lịch, với AI giả và Redmine giả.

- [X] T058 [US2] Test (e2e): US2 dán báo cáo, phân tích, sửa một dòng, ghi, thấy giờ trên lịch, `a_report_becomes_logtime` trong `A/report_ui_tests.rs` (đỏ tới T139)
- [X] T059 [US2] Characterize: US2/AC1 chuyển `build_view`, `settle_dates`, bỏ nghỉ đã ghi và test của `src-tauri/src/ai_commands.rs` sang `S/report.rs`
- [X] T060 [US2] Test (e2e): US2/AC1 SC-005 phân tích có tiến trình, chuyển trang trong lúc chờ dưới 0,2 giây, quay lại vẫn thấy, `analysis_survives_leaving_the_page` trong `A/report_ui_tests.rs`
- [X] T061 [US2] Viết gọi phân tích trong `S/report.rs`, `A/model/report.rs` và ô báo cáo trong `A/report.rs` (làm T060 đạt)
- [X] T062 [US2] Test (unit): US2/AC2 bản nháp giữ theo trang và theo ngày, đổi task cha áp cho mọi ngày, việc lặp lại ở ngày không báo cáo bỏ tick, `choices_apply_to_every_day` trong `S/draft/tests.rs`
- [X] T063 [US2] Viết `S/draft/mod.rs` thay `drafts.ts`, `missing.ts` và phần lựa chọn của `reportFlow.tsx` (làm T062 đạt)
- [X] T064 [US2] Test (e2e): US2/AC2 sửa giờ, bỏ chọn, đổi task cha và task con, `edit_the_result_by_day` trong `A/report_ui_tests.rs`
- [X] T065 [US2] Viết `A/report_day.rs` và `A/issue_picker.rs` (làm T064 đạt)
- [X] T066 [US2] Test (unit): US2/AC8 chặn khi thiếu task cha, tên, tracker, trường bắt buộc hoặc ngày quá 24h, `a_day_never_passes_24_hours` trong `S/draft/tests.rs`
- [X] T067 [US2] Viết điều kiện chặn trong `S/draft/blockers.rs` (làm T066 đạt)
- [X] T068 [US2] Test (unit): US2/AC3 kế hoạch ghi gồm logtime, task con mới, việc lặp lại và issue nghỉ cho từng ngày nghỉ, `the_plan_lists_everything_to_create` trong `S/draft/tests.rs`
- [X] T069 [US2] Viết `S/draft/plan.rs` và dựng issue nghỉ trong `C/leave.rs` thay `buildLeave` của `leave.ts` (làm T068 đạt)
- [X] T070 [US2] Test (e2e): US2/AC3 không ghi gì trước **Ghi ngay**, task con mới phải tick xác nhận, `nothing_is_written_before_confirming` trong `A/write_ui_tests.rs`
- [X] T071 [US2] Viết `A/write_dialog.rs` (làm T070 đạt)
- [X] T072 [US2] Test (unit): US2/AC5 ghi bị từ chối quay về xác nhận, thử lại dở dang giữ phần đã ghi, mục ghi lại thay mục lỗi, `a_refused_retry_keeps_the_result` trong `S/draft/phase.rs`
- [X] T073 [US2] Viết `S/draft/phase.rs` thay `writePhase.ts` (làm T072 đạt)
- [X] T074 [US2] Test (integration): US2/AC5 US2/AC8 mục đã ghi không gửi lại, mục lỗi gửi lại được, giờ trên Redmine được tính vào giới hạn, `retry_sends_only_what_failed` trong `R/write.rs`
- [X] T075 [US2] Chuyển ghi, thử lại, xem trước và khoá một lô một lúc từ `src-tauri/src/plan_commands.rs` sang `S/write.rs` (làm T074 đạt)
- [X] T076 [US2] Test (e2e): US2/AC4 EC3 đang ghi thì khoá nút, bấm đúp và Enter không tạo lô thứ hai, `a_double_click_writes_once` trong `A/write_ui_tests.rs`
- [X] T077 [US2] Khoá thao tác trong `A/write_dialog.rs` và `A/model/batches.rs` (làm T076 đạt)
- [X] T078 [US2] Test (e2e): US2/AC5 **Thử lại phần lỗi** trong hộp thoại, `retry_from_the_dialog` trong `A/write_ui_tests.rs`
- [X] T079 [US2] Viết kết quả và thử lại trong `A/write_dialog.rs` (làm T078 đạt)
- [X] T080 [US2] Characterize: EC2 100 lượt ghi với mất mạng và 5xx chèn ngẫu nhiên không tạo trùng, `faults_never_duplicate` trong `R/write_faults.rs`. Đạt ngay: engine đã chống trùng; phá dòng `interrupted` thì test phát hiện
- [X] T081 [US2] Sửa đường ghi trong `S/write.rs` cho tới khi test đạt; nếu đạt ngay thì đổi T080 thành Characterize (làm T080 đạt)
- [X] T082 [US2] Test (e2e): EC4 đóng cửa sổ hoặc thoát khi đang ghi thì hỏi trước, `quitting_asks_while_writing` trong `A/write_ui_tests.rs`
- [X] T083 [US2] Nối `A/model/quit.rs` vào đóng cửa sổ và `Quit` trong `A/workspace.rs` (làm T082 đạt)
- [X] T084 [US2] Characterize: US2/AC6 Khớp nhanh để trống giờ việc chưa nhận ra và nghỉ phép, kèm ghi chú của ngày, `unknown_work_stays_free` trong `S/quick.rs`. Đạt ngay ở bước đỏ: phần này đã có trong `ai-bridge::report::memory` và `S/draft/day.rs`
- [X] T085 [US2] Chuyển Khớp nhanh, nhớ task và ghi chú ngày (`unmatched.ts`) sang `S/quick.rs` (làm T084 đạt)
- [X] T086 [US2] Test (e2e): US2/AC6 bốn kịch bản của `tests/e2e/quick-match.test.mjs`: việc lạ, nghỉ nửa buổi, tự điền đủ ngày, điền ngày thiếu (kịch bản cuối ở T098), `quick_match_keeps_the_old_results` trong `A/report_ui_tests.rs`
- [X] T087 [US2] Nối **Khớp nhanh** vào `A/report.rs` và `A/day_panel.rs` (làm T086 đạt)
- [X] T088 [US2] Test (integration): US2/AC7 chỉ lấy tin của chính người dùng, chỉ gọi lệnh đọc, `messages_are_read_only` trong `R/gchat.rs`
- [X] T089 [US2] Chuyển lấy group và tin nhắn từ `src-tauri/src/gchat_commands.rs` sang `S/gchat.rs` (làm T088 đạt)
- [X] T090 [US2] Test (e2e): US2/AC7 chọn group và khoảng ngày, tin vào ô báo cáo, không thêm trùng, `chat_messages_become_the_report` trong `A/report_ui_tests.rs`
- [X] T091 [US2] Viết `A/gchat_dialog.rs` (làm T090 đạt)
- [X] T092 [US2] Test (integration): EC7 agent chưa cài, chưa đăng nhập, quá giờ, bị huỷ, `a_failed_agent_writes_nothing` trong `R/ai.rs`
- [X] T093 [US2] Chuyển chạy agent, huỷ và dò công cụ (`ai_commands.rs`, `tools.rs` của `src-tauri/src/`) sang `S/ai.rs` (làm T092 đạt)
- [X] T094 [US2] Test (e2e): EC7 EC8 báo lỗi AI và nút huỷ, `Enter` khi đang ghép chữ không gửi, báo cáo rất dài và ký tự lạ, `input_survives_errors_and_composing` trong `A/report_ui_tests.rs`
- [X] T095 [US2] Hoàn tất ô báo cáo trong `A/report.rs` (làm T094 đạt)
- [X] T096 [US2] Test (unit): US2/AC9 chọn ngày thiếu giờ, lấy tin ngày đó và sáng hôm sau, ngày không có tin để riêng, `short_days_and_their_messages` trong `C/missing.rs`
- [X] T097 [US2] Viết `C/missing.rs` theo `CalendarPage.tsx` và `ReportComposer.tsx` (làm T096 đạt)
- [X] T098 [US2] Test (e2e): US2/AC9 US2/AC6 **Điền N ngày thiếu** để trống giờ việc lạ và ghi một lần, `filling_short_days` trong `A/fill_ui_tests.rs`
- [X] T099 [US2] Nối **Điền N ngày thiếu** trong `A/calendar.rs` và `A/report.rs` (làm T098 đạt)
- [X] T100 [US2] Test (unit): US2/AC11 việc lặp lại còn thiếu của cả tháng tới hôm nay, `recurring_work_still_due` trong `C/recurring.rs`
- [X] T101 [US2] Viết phần cả tháng trong `C/recurring.rs` thay `recurring.ts` và `monthRecurring` (làm T100 đạt)
- [X] T102 [US2] Test (e2e): US2/AC11 bỏ chọn theo ngày và theo việc rồi xác nhận một lần, `recurring_work_of_the_month` trong `A/fill_ui_tests.rs`
- [X] T103 [US2] Viết `A/recurring_fill.rs` và nút ghi nhanh trong `A/day_panel.rs` (làm T102 đạt)
- [X] T104 [US2] Characterize: US2/AC10 thứ tự task cha gần đây, chuyển test `recent_parents` của `src-tauri/src/plan_commands.rs` sang `S/issues.rs`
- [X] T105 [US2] Test (integration): US2/AC10 tìm issue theo số và tên, lấy trường bắt buộc, tạo task con, `required_fields_are_found` trong `R/fields.rs`
- [X] T106 [US2] Viết tra cứu issue, task con, tracker, hoạt động và trường bắt buộc trong `S/issues.rs` (làm T105 đạt)
- [X] T107 [US2] Test (e2e): US2/AC10 ghi tay vào issue hoặc task con mới, điền trường bắt buộc, có xác nhận, `log_by_hand` trong `A/entry_ui_tests.rs`
- [X] T108 [US2] Viết `A/add_entry.rs` (làm T107 đạt)
- [X] T109 [US2] Characterize: EC9 chứng chỉ tự ký chỉ qua khi đã chọn chấp nhận, `self_signed_needs_the_option` trong `R/tls.rs` (server `openssl s_server`). Đạt ngay ở bước đỏ: `S/redmine.rs` đã truyền lựa chọn này cho mọi client
- [X] T110 [US2] Truyền `accept_invalid_certs` cho mọi client trong `S/redmine.rs`; nếu T109 đạt ngay thì đổi thành Characterize (làm T109 đạt)
- [X] T111 [US2] Test (e2e): US2/AC12 mục đã ghi bị khoá, mở lại app không ghi lại được, `a_written_report_cannot_be_written_again` trong `A/write_ui_tests.rs`
- [X] T112 [US2] Đánh dấu đã ghi, xoá bản phân tích đã lưu, nhớ task và báo kết quả trong `A/model/report.rs` (làm T111 đạt)
- [X] T113 [US2] Test (unit): US2/AC13 kế hoạch ghi lại mang `replaces` của mục bị từ chối, cả với form ghi tay và xin nghỉ, `rewriting_replaces_the_refused_entry` trong `S/draft/tests.rs`
- [X] T114 [US2] Giữ mục bị từ chối và điền `replaces` trong `S/draft/plan.rs` (làm T113 đạt)
- [X] T115 [US2] Test (e2e): US2/AC14 chữ, lựa chọn và form còn sau khi chuyển trang, đổi Redmine thì bỏ, `drafts_survive_navigation` trong `A/report_ui_tests.rs`
- [X] T116 [US2] Giữ bản nháp theo ô trong `A/model/report.rs`, xoá khi đổi địa chỉ (làm T115 đạt)
- [X] T117 [US2] Test (e2e): US2/AC15 chọn hoạt động, hoạt động nghỉ phép không được mời, `pick_an_activity` trong `A/report_ui_tests.rs`
- [X] T118 [US2] Ô **Hoạt động** trong `A/report_day.rs` (làm T117 đạt)
- [X] T119 [US2] Test (unit): US2/AC16 chọn, bỏ chọn tất cả; bỏ việc chưa có task cha thì ghim giờ việc còn lại, `dropping_parentless_work_keeps_the_other_hours` trong `S/draft/tests.rs`
- [X] T120 [US2] Viết trong `S/draft/mod.rs` và hai nút trong `A/report_day.rs` (làm T119 đạt)
- [X] T121 [US2] Test (e2e): US2/AC17 bỏ kết quả giữ chữ, mở lại app không thấy kết quả cũ, `discard_keeps_the_text` trong `A/report_ui_tests.rs`
- [X] T122 [US2] Nút **Bỏ kết quả** trong `A/report.rs` (làm T121 đạt)
- [X] T123 [US2] Test (e2e): US2/AC18 ngày thiếu báo cáo, câu hỏi, việc bỏ qua kèm lý do, ngày chưa tới, `the_result_says_what_it_left_out` trong `A/report_ui_tests.rs`
- [X] T124 [US2] Các thông báo đó trong `A/report_day.rs` (làm T123 đạt)
- [X] T125 [US2] Test (unit): US2/AC19 đọc giờ có dấu phẩy, làm tròn, tổng và cảnh báo của ngày, `a_day_adds_up_its_hours` trong `S/draft/tests.rs`
- [X] T126 [US2] Viết trong `S/draft/day.rs` và đầu ngày trong `A/report_day.rs` (làm T125 đạt)
- [X] T127 [US2] Test (e2e): US2/AC20 độ tin cậy, Đã nhớ, lý do, vấn đề, lời nhắc phân tích cấu trúc, `the_result_explains_its_choices` trong `A/report_ui_tests.rs`
- [X] T128 [US2] Hiện các nhãn đó trong `A/report_day.rs` và `A/report.rs` (làm T127 đạt)
- [X] T129 [US2] Test (e2e): US2/AC21 thời gian, dòng tiến trình và huỷ, `the_run_log_can_be_cancelled` trong `A/report_ui_tests.rs`
- [X] T130 [US2] Viết `A/ai_log.rs` dùng chung cho báo cáo và hồ sơ Redmine (làm T129 đạt)
- [X] T131 [US2] Test (e2e): US2/AC22 lọc không dấu và theo số, chỉ task gốc cho task cha, dùng phím, `find_a_task_without_accents` trong `A/report_ui_tests.rs`
- [X] T132 [US2] Hoàn thiện `A/issue_picker.rs` theo `IssuePicker.tsx` (làm T131 đạt)
- [X] T133 [US2] Test (e2e): US2/AC23 xem trước request, Esc không đóng khi đang ghi, nút xem lịch sử, `preview_and_no_escape_while_writing` trong `A/write_ui_tests.rs`
- [X] T134 [US2] Xem trước và khoá đóng trong `A/write_dialog.rs` (làm T133 đạt)
- [X] T135 [US2] Test (e2e): US2/AC24 từng lỗi có câu riêng, giờ mặc định, không có hoạt động nghỉ phép, `the_entry_form_says_what_is_wrong` trong `A/entry_ui_tests.rs`
- [X] T136 [US2] Kiểm dữ liệu trong `A/add_entry.rs` theo `AddEntryForm.tsx` (làm T135 đạt)
- [X] T137 [US2] Test (e2e): US2/AC25 khoảng nhanh, giới hạn 62 ngày, bỏ tick, nhớ group, chưa kết nối, `pick_messages_from_a_group` trong `A/report_ui_tests.rs`
- [X] T138 [US2] Viết `A/date_range.rs` và hoàn thiện `A/gchat_dialog.rs` (làm T137 đạt)
- [X] T139 [US2] Nối phân tích, sửa, ghi và cập nhật lịch trong `A/workspace.rs` (làm T058 đạt)
- [X] T246 [US2] Characterize: US2/AC6 việc lặp lại không tự tick ở ngày chỉ kể nghỉ phép, và ngày nghỉ bỏ tick thì không gửi, `recurring_work_waits_on_a_day_that_only_tells_of_leave`, `an_unticked_day_off_is_not_sent` trong `S/draft/` (thêm sau khi chạy `scripts/tdd mutate`)
- [X] T247 [US2] Characterize: US2/AC10 thứ tự task cha gần đây và task cha không đọc được, `parents_come_in_the_order_they_were_logged_on`, `a_parent_that_cannot_be_read_is_said` trong `R/known.rs` (thêm sau `mutate`)
- [X] T248 [US2] Characterize: US2/AC1 giờ còn lại trừ nghỉ phép và giờ đã ghi, `leave_and_logged_hours_leave_less_to_split` trong `S/report/view.rs`; token Google dùng lại tới khi bị từ chối, `an_access_token_is_used_until_google_refuses_it` trong `R/gchat.rs` (thêm sau `mutate`)

**Checkpoint**: ghi được từ báo cáo; không có đường nào ghi mà không xác nhận.

---

## Phase 5: User Story 3 - Lịch sử, thử lại, đổi tên (Priority: P2)

**Goal**: xem lô ghi, thử lại, tiếp tục, đổi tên task.

**Independent Test**: với thư mục dữ liệu có sẵn vài lô, thử lại một lô lỗi và xem Redmine giả.

- [X] T140 [US3] Test (e2e): US3 mở Lịch sử, thử lại một lô có mục lỗi và thấy nó thành đã ghi, `retry_from_the_list` trong `A/history_ui_tests.rs` (đỏ tới T156)
- [X] T141 [US3] Test (e2e): US3/AC1 mọi lô, mới nhất ở trên, `batches_newest_first` trong `A/history_ui_tests.rs`
- [X] T142 [US3] Test (e2e): EC1 tháng chưa có logtime, ngày chưa có báo cáo và lịch sử trống đều nói chỗ này chứa gì và cách thêm mục đầu tiên, `empty_places_say_what_to_do` trong `A/states_ui_tests.rs`
- [X] T143 [US3] Viết `A/history.rs` dùng chung `A/model/batches.rs` (làm T141, T142 đạt)
- [X] T144 [US3] Test (e2e): US3/AC2 US3/AC6 thử lại mục lỗi và **Tiếp tục ghi phần còn lại** cho lô gián đoạn, `retry_and_resume` trong `A/history_ui_tests.rs`
- [X] T145 [US3] Characterize (integration): US3/AC6 tiếp tục lô gián đoạn chỉ ghi mục chưa ghi, `resume_writes_the_rest` trong `R/write.rs` (đạt ngay: `S/write.rs` của US1 đã chạy tiếp từng mục)
- [X] T146 [US3] Viết tiếp tục và danh sách lô trong `S/write.rs` và nút tương ứng trong `A/history.rs` (làm T144, T145 đạt)
- [X] T147 [US3] Characterize (integration): US3/AC4 đổi tên chỉ đổi tên task, giờ và ghi chú giữ nguyên, có trong lịch sử, `a_rename_changes_only_the_name` trong `R/rename.rs` (đạt ngay: `write_plan` đã nhận `renames` từ `logtime-engine`)
- [X] T148 [US3] Viết đổi tên trong `S/write.rs`; T147 đạt ngay nên không cần thêm code
- [X] T149 [US3] Test (e2e): US3/AC4 US3/AC5 đổi tên từ logtime có xác nhận, logtime nghỉ phép không có bút, không nút sửa giờ hay xoá, `only_the_name_can_change` trong `A/rename_ui_tests.rs`, không có nút hoàn tác
- [X] T150 [US3] Viết `A/rename.rs` và nút bút trong `A/day_panel.rs` (làm T149 đạt)
- [X] T151 [US3] Test (e2e): EC10 Lịch sử và hộp thoại ghi cùng thấy một trạng thái lô, `two_places_one_batch` trong `A/history_ui_tests.rs`
- [X] T152 [US3] Test (e2e): US3/AC7 đang tải khác trống, lỗi có Thử lại, trạng thái của lô cũ vẫn hiện, `history_loads_fails_and_shows_old_states` trong `A/history_ui_tests.rs`
- [X] T153 [US3] Trạng thái tải, lỗi và nhãn trạng thái trong `A/history.rs` (làm T152 đạt)
- [X] T154 [US3] Test (e2e): US3/AC8 lỗi từng mục, địa chỉ Redmine, điền trường rồi mới thử lại, `refused_fields_are_asked_before_retry` trong `A/history_ui_tests.rs`
- [X] T155 [US3] Ô trường bắt buộc dùng chung với hộp thoại ghi trong `A/history.rs` (làm T154 đạt)
- [X] T156 [US3] Cho Lịch sử và hộp thoại ghi quan sát chung một danh sách lô trong `A/history.rs` (làm T140, T151 đạt)

**Checkpoint**: mọi lần ghi đều xem lại được và phần lỗi ghi lại được.

---

## Phase 6: User Story 4 - Nghỉ phép (Priority: P2)

**Goal**: xin nghỉ cả ngày hoặc nửa ngày, xem số ngày còn lại.

**Independent Test**: xin nghỉ một ngày với Redmine giả rồi mở trang Ngày nghỉ.

- [X] T157 [US4] Test (e2e): US4 xin nghỉ một ngày rồi thấy ở trang Ngày nghỉ, `request_leave_then_see_it` trong `A/leave_ui_tests.rs` (đỏ tới T169)
- [X] T158 [US4] Test (unit): US4/AC4 ngày lễ, cuối tuần, đã nghỉ đủ, chỉ còn nửa buổi, vượt phép năm, `why_a_day_takes_no_leave` trong `C/leave.rs`
- [X] T159 [US4] Viết điều kiện xin nghỉ trong `C/leave.rs` theo `LeaveForm.tsx` (làm T158 đạt)
- [X] T160 [US4] Test (unit): US4/AC3 số ngày đã dùng và còn lại theo loại, làm tròn nửa ngày, `balances_count_half_days` trong `C/leave.rs`
- [X] T161 [US4] Viết `leave_year` trong `C/leave.rs` theo `leave.ts` (làm T160 đạt)
- [X] T162 [US4] Test (integration): US4/AC1 US4/AC2 tìm loại nghỉ và task cha của tháng, tạo issue nghỉ và ghi giờ, `leave_goes_under_the_month_parent` trong `R/leave.rs`
- [X] T163 [US4] Chuyển `src-tauri/src/leave_commands.rs` sang `S/leave.rs` (làm T162 đạt)
- [X] T164 [US4] Test (e2e): US4/AC1 US4/AC2 xác nhận trước khi ghi, thiếu cài đặt thì chỉ chỗ điền, `leave_needs_settings_and_a_confirm` trong `A/leave_ui_tests.rs`
- [X] T165 [US4] Viết form xin nghỉ trong `A/leave_form.rs` và `A/day_panel.rs` (làm T164 đạt)
- [X] T166 [US4] Test (e2e): US4/AC3 trang Ngày nghỉ theo năm, đang tải, lỗi có thử lại, `balances_by_year` trong `A/leave_ui_tests.rs`, gồm trạng thái chưa cài loại nghỉ và nút **Làm mới**
- [X] T167 [US4] Test (e2e): US4/AC5 tên issue theo lựa chọn, số ngày còn lại, task cha hoặc lỗi, `the_leave_form_shows_what_it_will_make` trong `A/leave_ui_tests.rs`
- [X] T168 [US4] Hoàn thiện `A/leave_form.rs` theo `LeaveForm.tsx` (làm T167 đạt)
- [X] T169 [US4] Viết `A/leave.rs` (làm T157, T166 đạt)

**Checkpoint**: luồng nghỉ phép ngang bản cũ.

---

## Phase 7: User Story 5 - Cài đặt, việc lặp lại, AI (Priority: P2)

**Goal**: đủ mọi mục cài đặt của bản cũ, không mất thay đổi.

**Independent Test**: sửa, chuyển trang, lưu, mở lại app.

- [X] T170 [US5] Test (e2e): US5 sửa vài cài đặt, lưu, mở lại app vẫn còn, `settings_round_trip` trong `A/settings_ui_tests.rs` (đỏ tới T197)
- [X] T171 [US5] Test (e2e): US5/AC1 chuyển trang khi chưa lưu thì hỏi ở lại, bỏ hay lưu, `leaving_unsaved_settings_asks` trong `A/settings_ui_tests.rs`
- [X] T172 [US5] Viết `A/settings.rs` (khung các mục, thanh lưu, hỏi khi rời trang) (làm T171 đạt)
- [X] T173 [US5] Characterize: US5/AC4 việc lặp lại đến hạn đúng thứ trong tuần, `due_on_its_weekdays_and_workdays_only` trong `C/recurring.rs`
- [X] T174 [US5] Test (unit): US5/AC4 giờ mỗi ngày, giờ nhắc và việc lặp lại sai thì không lưu, câu báo như bản cũ, `invalid_settings_are_refused` trong `S/settings.rs`
- [X] T175 [US5] Chuyển kiểm tra của `save_settings` sang `S/settings.rs` (làm T174 đạt)
- [X] T176 [US5] Test (e2e): US5/AC4 thêm, tạm dừng, xoá việc lặp lại và thấy nó khi khớp nhanh, `declare_recurring_work` trong `A/settings_ui_tests.rs`, cảnh báo khi việc hằng ngày quá nửa định mức
- [X] T177 [US5] Viết `A/settings_work.rs` (lịch, nghỉ phép, ghi giờ mặc định, việc lặp lại) (làm T176 đạt)
- [X] T178 [US5] Test (integration): US5/AC3 US5/AC7 chạy thử từng agent, phân tích và lưu hồ sơ, ghi chú vào lần phân tích sau, `the_profile_reaches_the_prompt` trong `R/ai.rs`
- [X] T179 [US5] Chuyển chạy thử và hồ sơ Redmine sang `S/ai.rs` (làm T178 đạt)
- [X] T180 [US5] Test (integration): US5/AC5 đăng nhập chỉ xin quyền đọc, huỷ và ngắt được, `sign_in_asks_read_only` trong `R/gchat.rs`
- [X] T181 [US5] Chuyển kết nối, huỷ, ngắt Google sang `S/gchat.rs` (làm T180 đạt)
- [X] T182 [US5] Test (integration): US5/AC8 quên ghi nhớ và xoá key không đụng Redmine, `forgetting_is_local` trong `R/forget.rs`
- [X] T183 [US5] Viết quên ghi nhớ và xoá key trong `S/quick.rs` và `S/settings.rs` (làm T182 đạt)
- [X] T184 [US5] Test (e2e): US5/AC3 US5/AC5 US5/AC7 chọn agent, chạy thử, sửa ghi chú, kết nối Google, `ai_and_chat_settings` trong `A/settings_ui_tests.rs`
- [X] T185 [US5] Viết `A/settings_ai.rs` và `A/settings_account.rs` (làm T184 đạt)
- [X] T186 [US5] Test (e2e): US5/AC6 US5/AC8 mở thư mục log, xoá key, quên hết, `housekeeping_actions` trong `A/settings_ui_tests.rs`
- [X] T187 [US5] Test (e2e): US5/AC9 đang tải, lỗi có Thử lại, chữ đã gõ còn, `settings_load_and_fail` trong `A/settings_ui_tests.rs`
- [X] T188 [US5] Trạng thái tải và lỗi trong `A/settings.rs` (làm T187 đạt)
- [X] T189 [US5] Test (unit): US5/AC10 hai dạng ngày, ngày không có thật, không có ngày làm việc, `holidays_and_workdays_are_checked` trong `S/settings.rs`
- [X] T190 [US5] Chuyển `parseHolidays` và các kiểm tra của `SettingsPage.tsx` sang `S/settings.rs` (làm T189 đạt)
- [X] T191 [US5] Test (e2e): US5/AC11 tìm loại nghỉ, sửa số ngày và hoạt động, chưa lưu thì chưa giữ, `discover_leave_types` trong `A/settings_ui_tests.rs`
- [X] T192 [US5] Phần Nghỉ phép trong `A/settings_work.rs` theo `LeaveSettings.tsx` (làm T191 đạt)
- [X] T193 [US5] Test (e2e): US5/AC12 lệnh cài, khoá chạy thử khi chưa lưu, dùng gợi ý, `tools_and_suggestions` trong `A/settings_ui_tests.rs`
- [X] T194 [US5] Trạng thái công cụ và gợi ý trong `A/settings_ai.rs` (làm T193 đạt)
- [X] T195 [US5] Test (integration): US5/AC13 bị từ chối API key thì chạy lại không dùng cấu hình Claude và lưu lựa chọn, `a_rejected_key_falls_back_to_the_login` trong `R/ai.rs`
- [X] T196 [US5] Chuyển `run_agent` và `is_auth_error` sang `S/ai.rs` (làm T195 đạt)
- [X] T197 [US5] Viết `A/settings_app.rs` và phần máy (mở thư mục, trình duyệt) trong `S/system.rs` (làm T170, T186 đạt)

**Checkpoint**: không còn mục cài đặt nào phải mở bản cũ.

---

## Phase 8: User Story 6 - Bàn phím, menu, cửa sổ nhỏ (Priority: P2)

**Goal**: làm mọi việc chính bằng phím, dùng được ở 800×500, menu trong cửa sổ trên Linux.

**Independent Test**: chỉ bàn phím, từ lịch tới hộp thoại ghi rồi đóng.

- [X] T198 [US6] Test (e2e): US6 chỉ bằng phím đi từ lịch tới ghi logtime, phân tích, mở và đóng hộp thoại, `keyboard_only_from_calendar_to_write` trong `A/keys_ui_tests.rs` (đỏ tới T210)
- [X] T199 [US6] Test (unit): US6/AC1 mỗi lệnh khai một lần, phím không trùng, `Cmd` hoặc `Ctrl` đúng hệ, `every_command_is_declared_once` trong `A/menus.rs`
- [X] T200 [US6] Hoàn thiện bảng lệnh theo `contracts/ui.md` trong `A/menus.rs` (làm T199 đạt)
- [X] T201 [US6] Test (e2e): US6/AC1 US6/AC2 `Mod+1` tới `Mod+4`, `Mod+,`, bảng lệnh và mục đang chọn, `shortcuts_reach_every_page` trong `A/keys_ui_tests.rs`, cùng `←`, `→`, `T` ở Lịch
- [X] T202 [US6] Viết `A/palette.rs`, menu macOS và phím của lưới ngày (làm T201 đạt)
- [X] T203 [US6] Test (e2e): US6/AC4 `Esc` đóng hộp thoại và bảng lệnh, phím chạy tiếp ngay, `focus_returns_after_escape` trong `A/keys_ui_tests.rs`
- [X] T204 [US6] Trả focus trong `A/workspace.rs` thay `focus.ts` (làm T203 đạt)
- [X] T205 [US6] Test (e2e): US6/AC3 EC12 mọi trang và hộp thoại ghi dài ở 800×500 còn thấy nút chính, `everything_fits_800_by_500` trong `A/layout_ui_tests.rs`
- [X] T206 [US6] Chỉnh cuộn theo vùng trong các file trang của `A/` (làm T205 đạt)
- [X] T207 [US6] Test (e2e): US6/AC5 US6/AC6 nút hình có tooltip kèm phím, tên rất dài được cắt, `icons_are_named_and_long_names_cut` trong `A/layout_ui_tests.rs`
- [X] T208 [US6] Thêm tooltip và cắt chữ trong `A/workspace.rs` và các file trang (làm T207 đạt)
- [X] T209 [US6] Thêm `AppMenuBar` trên Linux trong `A/workspace.rs` theo app mẫu
- [X] T210 [US6] Nối `Mod+Enter`, `Mod+Shift+Enter`, `Mod+S` vào `A/report.rs` và `A/settings.rs` (làm T198 đạt)

**Checkpoint**: dùng được không cần chuột.

---

## Phase 9: User Story 7 - Nhắc giờ, khay, cập nhật (Priority: P3)

**Goal**: chạy nền, nhắc, lối tắt từ khay, tự cập nhật có chữ ký.

**Independent Test**: đồng hồ giả tới giờ nhắc; server cập nhật giả với file ký bằng khoá thử.

- [X] T211 [US7] Test (e2e): US7 đóng cửa sổ, tới giờ nhắc, mở lại từ khay vào việc ghi hôm nay, `remind_then_open_from_the_tray` trong `A/background_ui_tests.rs` (đỏ tới T237)
- [X] T212 [US7] Characterize: US7/AC1 US7/AC2 đến hạn, thiếu giờ, câu nhắc và nhắc đã tắt, chuyển logic và test của `src-tauri/src/reminder.rs` sang `C/reminder.rs`
- [X] T213 [US7] Characterize: US7/AC3 dòng trạng thái khay, chuyển `status` và test của `src-tauri/src/tray.rs` sang `C/reminder.rs`
- [X] T214 [US7] Test (e2e): US7/AC8 nhắc bật và có khay thì đóng là ẩn, tắt nhắc thì đóng là thoát, trạng thái còn khi mở lại, `closing_hides_only_with_reminders` trong `A/background_ui_tests.rs`
- [X] T215 [US7] Viết `QuitMode::Explicit`, mở lại cửa sổ và `on_reopen` trong `A/main.rs` và `A/workspace.rs` (làm T214 đạt)
- [X] T216 [US7] Test (e2e): US7/AC1 US7/AC3 báo một lần mỗi ngày khi thiếu, menu khay có giờ và bốn mục, không tự ghi, `the_tray_never_writes` trong `A/background_ui_tests.rs`
- [X] T217 [US7] Viết `A/tray.rs` (sau một trait để test thay được), nhắc giờ trong `A/model/reminder.rs`, thông báo bằng `show_system_notification` (làm T216 đạt)
- [X] T218 [US7] Test (e2e): EC13 tạo khay lỗi thì app vẫn chạy và đóng là thoát, `no_tray_means_closing_quits` trong `A/background_ui_tests.rs`
- [X] T219 [US7] Xử lý lỗi khay trong `A/tray.rs` (làm T218 đạt)
- [X] T220 [US7] Test (integration): US7/AC9 bật, tắt mở cùng máy đúng tên, file và `--hidden` như bản cũ, `autostart_matches_the_old_app` trong `R/autostart.rs` với `HOME` tạm
- [X] T221 [US7] Viết mở cùng máy bằng `auto-launch` trong `S/system.rs` và `--hidden` trong `A/main.rs` (làm T220 đạt)
- [X] T222 [US7] Tạo khoá thử, file cập nhật mẫu và chữ ký bằng `@tauri-apps/cli` trong `R/fixtures/update/` (không commit khoá bí mật)
- [X] T223 [US7] Test (integration): US7/AC4 đọc `latest.json` do `scripts/ci/latest-json.sh` sinh, chỉ nhận bản mới hơn, có Có gì mới, `reads_the_released_manifest` trong `R/update.rs`
- [X] T224 [US7] Viết kiểm tra bản mới trong `S/update.rs` và so phiên bản trong `C/version.rs` theo `useUpdate.ts` (làm T223 đạt)
- [X] T225 [US7] Test (integration): US7/AC5 EC14 chữ ký đúng thì thay được bundle mẫu, sai hoặc tải dở thì giữ nguyên, `only_a_signed_file_is_installed` trong `R/update.rs`
- [X] T226 [US7] Viết tải, kiểm chữ ký và cài (macOS đổi chỗ bằng `rename`, Ubuntu `pkexec dpkg -i`) trong `S/update.rs`, khoá công khai là hằng số (làm T225 đạt)
- [X] T227 [US7] Test (e2e): US7/AC4 dấu báo ở điều hướng và thanh trạng thái, chỉ báo một lần, `a_new_version_is_announced_once` trong `A/update_ui_tests.rs`
- [X] T228 [US7] Viết `A/model/update.rs` kiểm lúc mở và sáu giờ một lần (làm T227 đạt)
- [X] T229 [US7] Test (e2e): US7/AC6 đang ghi hoặc AI đang chạy thì không khởi động lại, `an_update_waits_for_writes` trong `A/update_ui_tests.rs`
- [X] T230 [US7] Viết `A/update_dialog.rs` và khởi động lại qua `A/model/quit.rs` (làm T229 đạt)
- [X] T231 [US7] Test (e2e): US7/AC7 không tự cài được thì nói rõ và cho chép lệnh cài, `the_install_command_is_the_fallback` trong `A/update_ui_tests.rs`
- [X] T232 [US7] Viết phần Phiên bản trong `A/settings_app.rs` (làm T231 đạt)
- [X] T233 [US7] Test (integration): US7/AC4 tên file phát hành và cấu trúc gói đúng `contracts/compatibility.md`, `release_assets_keep_their_names` trong `R/update.rs`
- [X] T234 [US7] Viết `scripts/package-deb.sh` (hai thư viện kèm, RUNPATH, giấy phép, `Depends` là tập con gói cũ) và sửa `scripts/package-macos.sh` (universal, ký ad-hoc) cùng `packaging/` (làm T233 đạt)
- [X] T235 [US7] Test (e2e): US7/AC11 ngày đủ giờ chỉ báo, khớp nhanh lấy tin hôm nay hoặc mở hộp chọn, `tray_shortcuts_respect_the_day` trong `A/background_ui_tests.rs`
- [X] T236 [US7] Xử lý lối tắt trong `A/day_panel.rs` theo `CalendarPage.tsx` (làm T235 đạt)
- [X] T237 [US7] Nối khay, nhắc, lối tắt ghi hôm nay và Khớp nhanh từ Google Chat trong `A/workspace.rs` (làm T211 đạt)
- [X] T248 [US7] Test (e2e): EC4 đóng cửa sổ lúc đang ghi thì hỏi, ghi tiếp dưới nền, mở lại không còn gì để ghi trùng, `a_write_goes_on_without_the_window` trong `A/background_ui_tests.rs`
- [X] T249 [US7] Giữ hộp thoại ghi sống tới khi Redmine trả lời và báo kết quả cho panel đang mở hoặc bản đã giữ, trong `A/write_dialog/mod.rs`, `A/day_panel/forms.rs`, `A/model/kept.rs` (làm T248 đạt)
- [X] T250 [US7] Test (e2e): EC4 FR-020 thoát từ Dock hoặc đăng xuất lúc đang ghi hay chưa lưu cài đặt thì bị chặn và hỏi, rảnh thì cho thoát ngay, `ending_from_the_dock_asks_first` trong `A/background_ui_tests.rs` (quyết định R0 chưa có trong mã)
- [X] T251 [US7] Thêm `applicationShouldTerminate:` vào delegate của GPUI trong `A/dock_quit.rs`, trả lời qua `A/leaving.rs` (làm T250 đạt)
- [X] T252 [US7] Characterize: US7/AC10 mở hộp cập nhật từ thanh bên thì thông báo biến mất, cài đặt chưa lưu thì không cập nhật, `unsaved_settings_are_not_lost_to_an_update` trong `A/update_ui_tests.rs` (thêm sau khi thử đột biến)
- [X] T253 [US7] Characterize: EC4 thử lại từ Lịch sử ghi tính là đang ghi ngay từ cú bấm, `a_retry_counts_as_writing_from_the_click_on` trong `A/history_ui_tests.rs` (thêm sau khi thử đột biến)
- [X] T254 [US2] Test (unit): EC15 giờ mới trên Redmine được trừ, việc đã log bị bỏ, lựa chọn còn nguyên, phần tự ghi không tính hai lần, `hours_logged_since_are_counted` trong `S/draft/tests_recheck.rs`
- [X] T255 [US2] Tách phần tính ngày trong `S/report/view.rs`, viết `Draft::recheck` trong `S/draft/recheck.rs` (làm T254 đạt)
- [X] T256 [US2] Test (e2e): EC15 mở lại trang thì giờ được tính lại, `an_open_result_follows_redmine` trong `A/recheck_ui_tests.rs`
- [X] T257 [US2] Test (e2e): EC15 giờ đổi ngay trước khi ghi thì dừng để xem, đọc hỏng thì không mở xác nhận, `a_write_checks_redmine_first` trong `A/recheck_ui_tests.rs`
- [X] T258 [US2] Đọc lại trong `A/model/recheck.rs`, gọi từ `A/report/mod.rs`, `A/workspace/mod.rs`, `A/day_panel/forms.rs` và `A/model/report_write.rs` (làm T256, T257 đạt)
- [X] T263 [US2] Characterize: EC15 báo cáo trong panel ngày cũng được tính lại khi mở lại, sau lần ghi khác và sau khi mở lại app, `the_report_of_a_day_follows_redmine_too` trong `A/recheck_ui_tests.rs` (thêm sau khi thử đột biến)
- [X] T264 [US2] Characterize: EC15 chuyển trang lúc đang chuẩn bị ghi không làm kẹt nút ghi, `coming_back_does_not_stop_a_write_on_its_way` trong `A/recheck_ui_tests.rs` (thêm sau khi thử đột biến)
- [X] T259 [US1] Test (e2e): US1/AC12 phần tô cao đúng tỉ lệ giờ, đủ giờ thì đầy, chưa log thì không có, `a_day_fills_with_its_hours` trong `A/calendar_ui_tests.rs`
- [X] T260 [US1] Tô màu ô ngày trong `A/calendar/grid.rs`, thêm nền tô vào `A/contrast.rs` (làm T259 đạt)
- [X] T261 [US5] Test (e2e): US5/AC14 thẻ trải hết trang, hai cột khi rộng, một cột ở 800×500, `settings_use_the_whole_page` trong `A/settings_ui_tests.rs`
- [X] T262 [US5] Bỏ giới hạn chiều rộng và xếp hai cột trong `A/settings/mod.rs` (làm T261 đạt)
- [X] T265 [US1] Test (e2e): US1/AC13 ô ngày dâng lần lượt khi mở lịch, giảm chuyển động thì hiện ngay, `things_move_into_place` trong `A/motion_ui_tests.rs`
- [X] T266 [US1] Test (e2e): US1/AC13 thanh giờ chạy từ mức cũ tới mức mới, `a_bar_follows_its_hours` trong `A/motion_ui_tests.rs`
- [X] T267 [US1] Viết `A/motion.rs` rồi dùng cho trang, thẻ, lời báo, form, thanh giờ, ô ngày và khung chờ; bỏ tên app trên thanh tiêu đề như Rowlens (làm T265, T266 đạt)
- [X] T268 [US1] Test (e2e): US1/AC14 số liệu tháng, ô báo cáo, lịch sử trống, thẻ và ô chọn trong Cài đặt trải hết chỗ, `sections_fill_the_page` trong `A/layout_ui_tests.rs`
- [X] T269 [US1] Cho các phần giãn trong `A/calendar/stats.rs`, `A/report/`, `A/history/mod.rs`, `A/settings/`, `A/widgets.rs` (làm T268 đạt)

**Checkpoint**: ngang bản cũ cả 7 story.

---

## Phase 10: Finish (chỉ khi cả 7 story xanh)

- [X] T238 Sửa `.github/workflows/ci.yml`, `.github/workflows/release.yml`, `scripts/release.sh`, `scripts/ci/check-version.sh`, `scripts/ci/sign-update.sh` (`npx` `@tauri-apps/cli` ghim phiên bản) và `scripts/install.sh` (build không cần Node, vẫn cài được bản cũ)
- [X] T239 Đặt phiên bản 0.12.0 trong `Cargo.toml` (lớn hơn 0.11.1) và để `scripts/release.sh`, `scripts/ci/check-version.sh` đọc từ đó
- [ ] T240 Kiểm tay theo `quickstart.md`: US6/AC7 trên Ubuntu; US7/AC10 cập nhật từ 0.11.1 trên cả hai hệ; giao diện, khay, thông báo, Keychain; gõ Telex và VNI; Google và ba agent thật; macOS 11 và máy Ubuntu thật (không đạt thì xin sửa FR-018); SC-001. CHƯA XONG: macOS 27 đã xem mọi trang, form, việc lặp lại, ghi, thoát khi đang ghi rồi ghi tiếp (không trùng), trên Redmine giả và Docker; còn cập nhật từ 0.11.1, khay, thông báo, Keychain, Telex/VNI thật, Google, agent thật chạy trọn, X11 thật, `amd64`, macOS 11
- [ ] T241 Xoá `src/`, `src-tauri/`, `tests/`, `package.json`, `package-lock.json`, `vite.config.ts`, `tsconfig.json`, `index.html`, `.prettierrc.json`, `.prettierignore` sau khi chuyển icon sang `packaging/`
- [ ] T242 Bỏ suite `web`, `e2e` và lệnh Node khỏi `.specify/tdd.json`; đổi mọi đích trong `Makefile` sang cargo (bỏ `mock`) và `.gitignore`
- [X] T243 [P] Cập nhật `README.md` (tiếng Việt, tên nút theo giao diện), `docs/development.md`, `AGENTS.md`, `DESIGN.md` và ảnh trong `docs/images/`
- [X] T244 Chạy `scripts/den-vang check`, rà `.den-vang/standard/checklist.md`, ghi ngoại lệ nếu có vào `.den-vang/app.json`
- [X] T245 Chạy `scripts/tdd gate` và sửa mọi thứ nó báo

---

## Dependencies & Execution Order

- Phase 1 → Phase 2 → US1 → US2 → US3 → US4 → US5 → US6 → US7 → Finish.
- US2 cần lịch của US1. US3 cần đường ghi của US2. US4 dùng `C/leave.rs` và hộp thoại ghi của US2. US5 cần khung của
  US1. US6 cần các trang của US1 tới US5. US7 cần cài đặt của US5.
- T026 và T029 là cổng rủi ro: nếu không đạt thì dừng, xin sửa spec rồi mới đi tiếp. Trong Finish, bản cũ chỉ bị xoá sau khi kiểm tay đạt (FR-019).
- Trong mỗi story: e2e test, rồi từng cặp, rồi nối. Nếu một test không đỏ được vì hành vi đã có, đổi task thành
  `Characterize:` và ghi lý do; không làm yếu test để ép đỏ.

### Parallel Opportunities

- Setup: T007. Foundational: cặp T011–T012, T016–T017, T022–T023.
- Sau US2, hai nhánh việc độc lập về file: US3 (`A/history.rs`, `A/rename.rs`) và US4 (`A/leave.rs`, `A/leave_form.rs`,
  `C/leave.rs`), trừ hai task cùng sửa `A/day_panel.rs` (T150, T165).
- Trong US2, các cặp logic thuần T096–T097 và T100–T101 làm song song được.
- Trong US7, phần cập nhật (T222–T234) độc lập với phần khay (T211–T221).

## Implementation Strategy

- **Mốc xem được đầu tiên**: hết US1 (mở bản mới, thấy lịch của mình). Đây là lúc nên xem giao diện.
- **Mốc dùng hằng ngày**: hết US2 và US3.
- **Mốc phát hành**: đủ 7 story và đã kiểm tay. Không phát hành bản thiếu story (FR-019).
