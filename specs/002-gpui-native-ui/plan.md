# Implementation Plan: Giao diện gốc của máy cho Redmine Logtime

**Branch**: `002-gpui-native-ui` | **Date**: 2026-12-29 | **Spec**: [spec.md](./spec.md) (đã duyệt 2026-12-29)

## Summary

Thay lớp Tauri 2 + React bằng app GPUI (`gpui-kit` 0.12). Theo cách chia của Màu Phim: lõi thuần, lớp dịch vụ làm mọi việc
nặng, giao diện chỉ vẽ và hỏi dịch vụ. Năm crate nghiệp vụ hiện có giữ nguyên hành vi. Phần đang nằm trong `src-tauri/`
(44 lệnh) và logic trong TypeScript chuyển sang Rust. Bản Tauri sống song song trên nhánh làm việc và chỉ bị xoá khi đủ 7 story.

## Technical Context

**Language/Version**: Rust 1.100, edition 2024 (`rust-toolchain.toml` mới, DV-TECH-1)

**Primary Dependencies**: `gpui-kit` 0.12 (vá `gpui-component` từ `vendor/`), `tokio`, `tracing`, `dirs`, `keyring` 3,
`tray-icon` 0.25 (Linux dùng `ksni`), `auto-launch` 0.6, `minisign-verify`, `flate2` + `tar`, `reqwest` 0.13

**Storage**: giữ nguyên `settings.json`, `redmine-profile.md`, `logtime.db` (SQLite), keychain; thêm `ui-state.json`
([contracts/compatibility.md](./contracts/compatibility.md))

**Testing**: `cargo test`; test giao diện trong cửa sổ test GPUI; Redmine thật trong Docker cho integration

**Target Platform**: macOS 11+ (universal), Ubuntu 22.04+ `amd64` (X11 và Wayland)

**Project Type**: desktop-app

**Performance Goals**: mở tới Lịch tháng trong 3 giây (SC-001); chuyển trang dưới 0,2 giây khi đang có việc chạy (SC-005)

**Constraints**: không chặn luồng giao diện; bản mới đọc thẳng dữ liệu bản cũ; người dùng bản cũ cập nhật được bằng nút
trong app cũ; mỗi file trang dưới 600 dòng

**Scale/Scope**: một người dùng; 6 màn hình (kết nối, lịch, ghi logtime, ngày nghỉ, lịch sử, cài đặt) và các hộp thoại

## Constitution Check

*Kiểm trước Phase 0 và kiểm lại sau Phase 1: kết quả như nhau.*

| Nguyên tắc | Cách đáp ứng | Đạt |
|---|---|---|
| I. Spec First | Spec đã duyệt; plan này chờ duyệt trước khi có code | ✅ |
| II. Test First | Mỗi hành vi có task test đỏ trước; đủ ba cấp; bảng Test Strategy bên dưới phủ 79 kịch bản và 14 edge case | ✅ |
| III. Safe by Default | Khoá chỉ ở keychain hoặc file `0600`; lớp dịch vụ đổi lỗi thô thành câu nói việc làm tiếp, chi tiết vào log | ✅ |
| Quality Gate | `scripts/tdd gate` và `scripts/den-vang check`; báo cáo cuối nói rõ phần nào chưa kiểm bằng tay | ✅ |

## Rủi ro đã thử và chưa thử

Chi tiết trong [research.md](./research.md).

| Điều cần biết | Kết quả thử ngày 2026-12-29 |
|---|---|
| GPUI, khay, đóng rồi mở lại cửa sổ trên macOS | Không lỗi trên macOS 27.3 (đọc log, chưa nhìn hình vẽ ra); binary khai `minos 11.0` |
| **macOS 11** | **Chưa xác minh**: không có máy; kiểm trước khi phát hành |
| Ubuntu 22.04: build, mở cửa sổ trên X11 và Wayland | Không lỗi trong container `arm64` (Xvfb, Weston 9); chưa nhìn hình vẽ ra |
| Ubuntu `amd64`, desktop GNOME thật, GPU thật, gõ Telex/VNI | **Chưa xác minh** |
| Ubuntu không có khay | Tạo khay trả lỗi rõ ràng, app vẫn chạy (EC13) |
| Cập nhật từ bản cũ trên Ubuntu | Thiếu `libxkbcommon-x11-0`, `libxcb-xkb1`; kèm trong gói thì hết thiếu |
| Phụ thuộc mới đặt cạnh crate hiện có | Cargo giải được; 113 test của năm crate đạt trên Rust 1.100 |

## Project Structure

### Documentation (this feature)

```text
specs/002-gpui-native-ui/
├── plan.md  research.md  data-model.md  quickstart.md
├── contracts/    service.md  compatibility.md  ui.md
└── tasks.md      (bước /speckit-tasks)
```

### Source Code (repository root)

```text
rust-toolchain.toml                 mới
crates/
├── redmine-client/ logtime-engine/ ai-bridge/ google-chat/    giữ hành vi
├── logtime-core/                   thêm logic thuần từ TS và src-tauri: nghỉ phép, ngày thiếu, việc lặp lại,
│                                   nhắc giờ, dòng trạng thái khay, so phiên bản
├── logtime-config/   (mới)         đường dẫn, settings, ui-state, keychain/file, log xoay vòng
├── logtime-service/  (mới)         mọi việc giao diện nhờ: lịch, báo cáo AI, khớp nhanh, ghi/thử lại/đổi tên,
│   ├── src/draft/                  nghỉ phép, Google Chat, cập nhật, mở cùng máy; bản nháp báo cáo (thuần)
│   └── tests/                      integration: Redmine trong Docker, SQLite và đĩa thật
└── logtime-app/      (mới)         GPUI
    ├── assets/                     theme.json, Archivo, codicons đang dùng
    └── src/
        ├── main.rs  workspace.rs  menus.rs  palette.rs  theme.rs  contrast.rs  runtime.rs  tray.rs
        ├── model/                  trạng thái sống theo app, không theo cửa sổ
        ├── calendar.rs  day_panel.rs  report.rs  report_day.rs  leave.rs  history.rs
        ├── settings.rs  settings_*.rs  setup.rs  write_dialog.rs  update_dialog.rs
        └── test_support.rs  *_ui_tests.rs
packaging/   (mới)                  Info.plist, .desktop, icon (chuyển từ src-tauri/icons)
scripts/     package-macos.sh, package-deb.sh (mới), install.sh, release.sh, ci/*
```

Xoá khi chuyển đổi (FR-019): `src/`, `src-tauri/`, `tests/`, `package*.json`, `vite.config.ts`, `tsconfig.json`,
`index.html`, `.prettierrc.json`.

**Structure Decision**: tên crate theo đúng hậu tố `-core`, `-config`, `-app` mà `scripts/den-vang` của repo này đòi, cộng
`-service` theo Màu Phim. Chỉ `logtime-app` phụ thuộc `gpui*`.

### Quyết định thiết kế chính

1. **Trạng thái thuộc app, không thuộc cửa sổ.** Đóng cửa sổ là huỷ cửa sổ thật (GPUI trên Linux không ẩn được); bản nháp,
   lần AI đang chạy, lô đang ghi nằm trong `model/` và còn nguyên khi mở lại (US2/AC1, US7/AC8).
2. **Một hàm quyết định thoát** cho nút đóng cửa sổ, `Quit`, menu khay và khởi động lại sau cập nhật (FR-020, DV-DATA-5).
3. **Một model cho mỗi dữ liệu**: Lịch sử và hộp thoại ghi cùng quan sát một danh sách lô (EC10, DV-DATA-1).
4. **Tokio riêng** cho I/O như app mẫu den-vang; view chỉ nhận kết quả (DV-ARCH-3).

### Thứ tự làm

Nền (toolchain, ba crate rỗng, theme, suite test) → US1 → US2 → US3 → US4 → US5 → US6 → US7 → đóng gói và chuyển đổi.
Kiểm tay trên bản đóng gói xong mới xoá bản Tauri. Làm trên nhánh `002-gpui-native-ui` và chỉ merge khi xong hết, vì người dùng tải `install.sh` thẳng từ nhánh mặc định.

## Complexity Tracking

| Lệch chuẩn | Vì sao cần | Cách đơn giản hơn bị loại vì |
|---|---|---|
| DV-LAYOUT-2, DV-LAYOUT-5: thanh điều hướng dọc thay cho thanh tab; không có `Cmd+T` và dời tab; `Cmd+W` đóng cửa sổ | Spec giữ bố cục bản cũ; 5 trang cố định, không mở thêm được | Thanh tab gợi ý đóng mở được trang, sai với app này |
| Tám crate thay vì ba | Năm crate nghiệp vụ đã có; thêm đúng config, service, app | Gộp lại là viết lại phần đang chạy tốt |
| `logtime-core` kéo `reqwest` gián tiếp qua `redmine-client` | Đã vậy từ trước, chỉ dùng kiểu dữ liệu | Tách kiểu ra crate nữa không đổi gì cho người dùng |
| Tự viết bộ cập nhật | den-vang và GPUI không có; spec đòi giữ (FR-017) | Chỉ hiện lệnh cài: người dùng đã không chọn |
| `.deb` kèm hai thư viện hệ thống | Bản cũ cập nhật bằng `dpkg -i`, không tự cài thêm phụ thuộc (US7/AC10) | Khai `Depends` sẽ làm cập nhật hỏng giữa chừng |
| CI còn Node, chỉ để ký bản phát hành | Cùng công cụ và khoá mà app cũ đang tin | Đổi công cụ ký có rủi ro bản cũ từ chối chữ ký |

## Test Strategy *(mandatory)*

Suite: `rust` (`cargo test --workspace`), `ui` (`cargo test -p logtime-app`, mới), `redmine` (integration với Redmine trong
Docker, mới). `web` và `e2e` (Node) giữ tới khi xoá giao diện cũ. E2E giao diện bấm và gõ thật trong cửa sổ test, với Redmine
giả trên `127.0.0.1`; AI là script giả, Google là server giả.

Cột Suite ghi suite của test integration hoặc e2e; test trong `A/` luôn thuộc `ui`, test trong `C/`, `S/`, `F/` thuộc `rust`.
Test cần Docker nằm sau feature `redmine-it` của `logtime-service`, nên suite `rust` chạy được khi không có Docker; suite
`redmine` bật feature đó. `docker/seed.rb` được thêm cấu trúc nghỉ phép theo tháng.

Viết tắt đường dẫn: `C/` = `crates/logtime-core/src/`, `F/` = `crates/logtime-config/src/`, `S/` =
`crates/logtime-service/src/`, `R/` = `crates/logtime-service/tests/`, `A/` = `crates/logtime-app/src/`.

| Behavior | Level | Suite | Test file | Needs |
|---|---|---|---|---|
| US1 main path | e2e | @ui | A/setup_ui_tests.rs | Redmine giả |
| US2 main path | e2e | @ui | A/report_ui_tests.rs | Redmine giả, AI giả |
| US3 main path | e2e | @ui | A/history_ui_tests.rs | Redmine giả |
| US4 main path | e2e | @ui | A/leave_ui_tests.rs | Redmine giả |
| US5 main path | e2e | @ui | A/settings_ui_tests.rs | – |
| US6 main path | e2e | @ui | A/keys_ui_tests.rs | – |
| US7 main path | e2e | @ui | A/background_ui_tests.rs | Redmine giả |
| US1/AC1 màn kết nối | e2e | @ui | A/setup_ui_tests.rs | – |
| US1/AC2 kết nối, lưu key | integration | @redmine | R/connect.rs | Docker Redmine |
| US1/AC3 lỗi kết nối | unit + e2e | @ui | S/message.rs, A/setup_ui_tests.rs | Redmine giả |
| US1/AC4 dữ liệu bản cũ | integration + e2e | @rust | R/upgrade.rs, A/setup_ui_tests.rs | thư mục mẫu bản 0.11 |
| US1/AC5 màu và giờ từng ngày | unit + e2e | @ui | C/calendar.rs, A/calendar_ui_tests.rs | – |
| US1/AC6 chi tiết ngày | integration | @redmine | R/month.rs | Docker Redmine |
| US1/AC7 đang tải khi đổi tháng | e2e | @ui | A/calendar_ui_tests.rs | Redmine giả chậm |
| US1/AC8 tổng hợp và nhảy tháng | unit + e2e | @ui | C/calendar.rs, A/calendar_ui_tests.rs | – |
| US2/AC1 AI chạy, đổi trang | e2e | @ui | A/report_ui_tests.rs | AI giả |
| US2/AC2 sửa kết quả theo ngày | unit + e2e | @ui | S/draft/, A/report_ui_tests.rs | – |
| US2/AC3 xác nhận trước khi ghi | e2e | @ui | A/write_ui_tests.rs | Redmine giả |
| US2/AC4 khoá nút khi ghi | e2e | @ui | A/write_ui_tests.rs | Redmine giả chậm |
| US2/AC5 thử lại mục lỗi | integration + e2e | @redmine | R/write.rs, A/write_ui_tests.rs | Docker Redmine |
| US2/AC6 Khớp nhanh | unit + e2e | @ui | S/quick.rs, A/report_ui_tests.rs | Redmine giả |
| US2/AC7 lấy tin Google Chat | integration + e2e | @rust | R/gchat.rs, A/report_ui_tests.rs | server giả |
| US2/AC8 chặn quá 24h | unit + integration | @redmine | S/draft/, R/write.rs | Docker Redmine |
| US2/AC9 điền ngày thiếu | unit + e2e | @ui | C/missing.rs, A/fill_ui_tests.rs | server giả |
| US2/AC10 ghi tay, trường bắt buộc | integration + e2e | @redmine | R/fields.rs, A/entry_ui_tests.rs | Docker Redmine |
| US2/AC11 việc lặp lại cả tháng | unit + e2e | @ui | C/recurring.rs, A/fill_ui_tests.rs | Redmine giả |
| US3/AC1 danh sách lô | e2e | @ui | A/history_ui_tests.rs | – |
| US3/AC2 thử lại từ Lịch sử | e2e | @ui | A/history_ui_tests.rs | Redmine giả |
| US3/AC4 đổi tên task | integration + e2e | @redmine | R/rename.rs, A/rename_ui_tests.rs | Docker Redmine |
| US3/AC5 không sửa, xoá logtime | e2e | @ui | A/rename_ui_tests.rs | – |
| US3/AC6 tiếp tục lô gián đoạn | integration + e2e | @redmine | R/write.rs, A/history_ui_tests.rs | Docker Redmine |
| US4/AC1 xin nghỉ | integration + e2e | @redmine | R/leave.rs, A/leave_ui_tests.rs | seed nghỉ phép |
| US4/AC2 thiếu cài đặt nghỉ | e2e | @ui | A/leave_ui_tests.rs | – |
| US4/AC3 số ngày nghỉ | unit + e2e | @ui | C/leave.rs, A/leave_ui_tests.rs | – |
| US4/AC4 lý do không cho nghỉ | unit | @rust | C/leave.rs | – |
| US5/AC1 hỏi khi chưa lưu | e2e | @ui | A/settings_ui_tests.rs | – |
| US5/AC2 cài đặt còn nguyên | integration | @rust | crates/logtime-config/tests/settings.rs | đĩa thật |
| US5/AC3 chạy thử agent | integration + e2e | @rust | R/ai.rs, A/settings_ui_tests.rs | AI giả |
| US5/AC4 khai việc lặp lại | unit + e2e | @ui | C/recurring.rs, A/settings_ui_tests.rs | – |
| US5/AC5 kết nối Google | integration + e2e | @rust | R/gchat.rs, A/settings_ui_tests.rs | server giả |
| US5/AC6 thư mục log, không lộ bí mật | integration + e2e | @rust | R/logging.rs, A/settings_ui_tests.rs | đĩa thật |
| US5/AC7 hồ sơ và ghi chú AI | integration + e2e | @rust | R/ai.rs, A/settings_ui_tests.rs | AI giả |
| US5/AC8 quên ghi nhớ, xoá key | integration + e2e | @rust | R/forget.rs, A/settings_ui_tests.rs | SQLite thật |
| US6/AC1 phím chuẩn, một nguồn | unit + e2e | @ui | A/menus.rs, A/keys_ui_tests.rs | – |
| US6/AC2 phím chuyển trang | e2e | @ui | A/keys_ui_tests.rs | – |
| US6/AC3 cửa sổ 800×500 | e2e | @ui | A/layout_ui_tests.rs | – |
| US6/AC4 Esc và focus | e2e | @ui | A/keys_ui_tests.rs | – |
| US6/AC5 tooltip nút hình | e2e | @ui | A/layout_ui_tests.rs | – |
| US6/AC6 tên dài | e2e | @ui | A/layout_ui_tests.rs | – |
| US6/AC7 | manual | – | quickstart.md | Ubuntu thật |
| US7/AC1 nhắc khi thiếu giờ | unit + e2e | @ui | C/reminder.rs, A/background_ui_tests.rs | Redmine giả |
| US7/AC2 tắt nhắc | unit | @rust | C/reminder.rs | – |
| US7/AC3 menu khay | unit + e2e | @ui | C/reminder.rs, A/background_ui_tests.rs | – |
| US7/AC4 báo bản mới | integration + e2e | @rust | R/update.rs, A/update_ui_tests.rs | server giả |
| US7/AC5 tải, kiểm chữ ký, cài | integration | @rust | R/update.rs | khoá ký thử, bundle mẫu |
| US7/AC6 đang bận thì không khởi động lại | e2e | @ui | A/update_ui_tests.rs | – |
| US7/AC7 lệnh cài dự phòng | e2e | @ui | A/update_ui_tests.rs | – |
| US7/AC8 đóng là ẩn | e2e | @ui | A/background_ui_tests.rs | – |
| US7/AC9 mở cùng máy | integration | @rust | R/autostart.rs | thư mục HOME tạm |
| US7/AC10 | manual | – | quickstart.md | bản 0.11 đã cài, macOS và Ubuntu |
| US1/AC9 màn kết nối kiểm ô nhập | e2e | @ui | A/setup_ui_tests.rs | Redmine giả |
| US1/AC10 ngày đủ giờ chỉ xem | e2e | @ui | A/calendar_ui_tests.rs | Redmine giả |
| US1/AC11 làm mới, máy chủ và người dùng | e2e | @ui | A/calendar_ui_tests.rs | Redmine giả |
| US1/AC12 ô ngày tô màu theo giờ | e2e | @ui | A/calendar_ui_tests.rs, A/contrast.rs | Redmine giả |
| US1/AC13 chuyển động | e2e | @ui | A/motion_ui_tests.rs | Redmine giả, đồng hồ giả |
| US1/AC14 các phần trải hết trang | e2e | @ui | A/layout_ui_tests.rs | Redmine giả |
| US3/AC7 Lịch sử đang tải, lỗi, trạng thái cũ | e2e | @ui | A/history_ui_tests.rs | dữ liệu mẫu |
| US3/AC8 lỗi từng mục và trường còn thiếu | e2e | @ui | A/history_ui_tests.rs | Redmine giả |
| US4/AC5 form xin nghỉ | e2e | @ui | A/leave_ui_tests.rs | Redmine giả |
| US7/AC11 lối tắt từ khay | e2e | @ui | A/background_ui_tests.rs | server giả |
| US2/AC12 ghi xong không ghi lại được | e2e | @ui | A/write_ui_tests.rs | Redmine giả |
| US2/AC13 ghi lại thay mục lỗi | unit | @rust | S/draft/tests.rs | – |
| US2/AC14 bản nháp còn khi chuyển trang | e2e | @ui | A/report_ui_tests.rs | Redmine giả |
| US2/AC15 chọn hoạt động cho từng việc | e2e | @ui | A/report_ui_tests.rs | Redmine giả |
| US2/AC16 chọn tất cả, bỏ việc chưa có task cha | unit | @rust | S/draft/tests.rs | – |
| US2/AC17 Bỏ kết quả | e2e | @ui | A/report_ui_tests.rs | Redmine giả |
| US2/AC18 ngày thiếu báo cáo, câu hỏi, việc bỏ qua | e2e | @ui | A/report_ui_tests.rs | AI giả |
| US2/AC19 giờ và tổng của ngày | unit | @rust | S/draft/tests.rs | – |
| US2/AC20 độ tin cậy, lý do, vấn đề | e2e | @ui | A/report_ui_tests.rs | AI giả |
| US2/AC21 tiến trình AI | e2e | @ui | A/report_ui_tests.rs | AI giả |
| US2/AC22 ô chọn task | e2e | @ui | A/report_ui_tests.rs | Redmine giả |
| US2/AC23 xem request, khoá khi ghi | e2e | @ui | A/write_ui_tests.rs | Redmine giả |
| US2/AC24 kiểm form ghi tay | e2e | @ui | A/entry_ui_tests.rs | Redmine giả |
| US2/AC25 hộp lấy tin Google Chat | e2e | @ui | A/report_ui_tests.rs | server giả |
| US5/AC9 Cài đặt đang tải và lỗi | e2e | @ui | A/settings_ui_tests.rs | Redmine giả lỗi |
| US5/AC10 kiểm ngày lễ và ngày làm việc | unit | @rust | S/settings.rs | – |
| US5/AC11 tìm loại nghỉ | e2e | @ui | A/settings_ui_tests.rs | Redmine giả |
| US5/AC12 công cụ, chạy thử, gợi ý | e2e | @ui | A/settings_ui_tests.rs | AI giả |
| US5/AC13 Claude từ chối API key | integration | @rust | R/ai.rs | AI giả |
| US5/AC14 Cài đặt hết chiều rộng | e2e | @ui | A/settings_ui_tests.rs | Redmine giả |
| EC1 trạng thái trống | e2e | @ui | A/states_ui_tests.rs | – |
| EC2 mất mạng giữa lúc ghi | integration | @rust | R/write_faults.rs | Redmine giả chèn lỗi, 100 lượt (SC-003) |
| EC3 bấm hai lần | e2e | @ui | A/write_ui_tests.rs | Redmine giả chậm |
| EC4 thoát khi đang ghi | e2e | @ui | A/write_ui_tests.rs | Redmine giả chậm |
| EC5 file hỏng hoặc mới hơn | integration + e2e | @rust | crates/logtime-config/tests/damaged.rs, A/states_ui_tests.rs | đĩa thật |
| EC6 không có keychain | unit | @rust | F/secrets.rs | vault giả |
| EC7 AI lỗi, quá giờ, huỷ | integration + e2e | @rust | R/ai.rs, A/report_ui_tests.rs | AI giả |
| EC8 chữ dài, ký tự lạ, đang ghép chữ | e2e | @ui | A/report_ui_tests.rs | – |
| EC9 chứng chỉ tự ký | integration | @rust | R/tls.rs | server TLS cục bộ |
| EC10 hai nơi cùng một lô | e2e | @ui | A/history_ui_tests.rs | – |
| EC11 lần đầu sau cập nhật, keychain từ chối | unit + integration | @rust | F/secrets.rs, R/upgrade.rs | vault giả |
| EC12 hộp thoại ghi ở 800×500 | e2e | @ui | A/layout_ui_tests.rs | – |
| EC13 không có khay | e2e | @ui | A/background_ui_tests.rs | khay giả báo lỗi |
| EC14 file cập nhật sai | integration | @rust | R/update.rs | khoá ký thử |
| EC15 giờ trên Redmine đã đổi | unit, e2e | @rust, @ui | S/draft/tests_recheck.rs, A/recheck_ui_tests.rs | Redmine giả |
| Giao diện thật: màu, chữ, menu macOS, khay, thông báo | manual | – | quickstart.md | macOS và Ubuntu |
| Gõ Telex và VNI thật trên macOS, X11, Wayland | manual | – | quickstart.md | bộ gõ |
| Đăng nhập Google thật và ba agent AI thật | manual | – | quickstart.md | tài khoản thật |
| Chạy trên macOS 11 | manual | – | quickstart.md | máy hoặc VM macOS 11 |
