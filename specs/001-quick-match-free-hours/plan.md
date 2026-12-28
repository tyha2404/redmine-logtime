# Implementation Plan: Khớp nhanh để trống giờ của việc chưa nhận ra

**Branch**: `fix/safe-writes-and-drafts` | **Date**: 2026-12-28 | **Spec**: [spec.md](./spec.md)

## Summary

Khớp nhanh ghi lại, theo từng ngày, các dòng nó chưa nhận ra và các ngày có nghỉ phép chưa ghi. Khi dựng kết quả, app tính
một lần số giờ phải để trống của mỗi ngày (`reserved`). Bộ chia giờ trừ phần này trước khi chia cho việc đã nhớ, nên bỏ chọn
việc không làm nó bị lấp lại. Thẻ ngày hiện ghi chú từ cùng dữ liệu đó. Bộ chia giờ `planner::allocate` không đổi.

## Technical Context

**Language/Version**: Rust 2024 (stable), TypeScript strict, React 19

**Primary Dependencies**: Tauri 2, Vite 8. Thêm cho test: `playwright-core` 1.66.1 (devDependency), `wiremock` (đã có trong
workspace) cho `src-tauri`

**Storage**: SQLite, kv `last_report` (JSON). Trường mới có giá trị mặc định, không cần chuyển đổi

**Testing**: `cargo test`, `node --test`; suite mới `@e2e`

**Target Platform**: macOS, Ubuntu

**Project Type**: desktop-app

**Performance Goals**: Khớp nhanh không gửi thêm request nào tới Redmine

**Constraints**: Phân tích bằng AI cho kết quả như cũ; bước 0.5h của bộ chia giờ giữ nguyên

**Scale/Scope**: 2 crate, 1 lệnh Tauri đổi dữ liệu trả về, 1 view

## Constitution Check

| Nguyên tắc | Trước Phase 0 | Sau Phase 1 |
|---|---|---|
| I. Spec First | Đạt, spec đã được duyệt | Đạt |
| II. Test First | Thiếu suite e2e | Đạt nếu duyệt suite `@e2e` và giới hạn của integration bên dưới |
| III. Safe by Default | Đạt, không thêm ghi, bí mật hay log | Đạt, log chỉ có số lượng, không có nội dung dòng |

## Project Structure

### Documentation (this feature)

```text
specs/001-quick-match-free-hours/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/report-view.md
└── tasks.md             # /speckit-tasks tạo
```

### Source Code (repository root)

```text
crates/ai-bridge/src/memory.rs     # quick_analysis: gom dòng chưa nhận ra và nghỉ phép theo ngày
crates/ai-bridge/src/report.rs     # Unmatched, DayCapacity::reserved, reserve_leave, reserve_unmatched, plan
src-tauri/src/ai_commands.rs       # build_view gọi hai hàm trên; test integration
src/api.ts                         # kiểu dữ liệu
src/unmatched.ts                   # nội dung ghi chú của thẻ ngày, không có React
src/reportFlow.tsx                 # DayGroup hiện ghi chú
src/mock.ts                        # Khớp nhanh của một ngày đọc báo cáo đã gõ; trừ reserved
tests/unmatched.test.mjs           # @web
tests/e2e/quick-match.test.mjs     # @e2e
tests/e2e/app.mjs                  # mở app mock trong Chrome
src/missing.ts                     # việc lặp lại chưa chọn sẵn ở ngày chỉ có dòng nghỉ phép
.specify/tdd.json, package.json    # suite e2e, playwright-core
.github/workflows/ci.yml           # chạy suite e2e
```

**Structure Decision**: Giữ cấu trúc hiện có. Quy tắc nằm trong `ai-bridge` cạnh `plan`, để frontend không tự tính.

## Test Strategy *(mandatory)*

| Behavior | Level | Suite | Test file | Needs |
|---|---|---|---|---|
| US1 main path | e2e | @e2e | tests/e2e/quick-match.test.mjs | Chrome |
| US1/AC1 | unit | @rust | crates/ai-bridge/src/report.rs, memory.rs | – |
| US1/AC1 | integration | @rust | src-tauri/src/ai_commands.rs | Redmine giả qua HTTP, SQLite thật |
| US1/AC1 | e2e | @e2e | tests/e2e/quick-match.test.mjs | Chrome |
| US1/AC2 | unit | @web | tests/unmatched.test.mjs | – |
| US1/AC2 | e2e | @e2e | tests/e2e/quick-match.test.mjs | Chrome |
| US1/AC3 | unit | @rust | crates/ai-bridge/src/report.rs | – |
| US1/AC4 | unit | @rust | crates/ai-bridge/src/report.rs | – |
| US1/AC4 | e2e | @e2e | tests/e2e/quick-match.test.mjs | Chrome |
| US1/AC5 | unit | @rust | crates/ai-bridge/src/report.rs | – |
| US2/AC1 | unit | @rust | crates/ai-bridge/src/report.rs, memory.rs | – |
| US2/AC1 | e2e | @e2e | tests/e2e/quick-match.test.mjs | Chrome |
| US2/AC2 | unit | @web | tests/unmatched.test.mjs | – |
| US2/AC2 | e2e | @e2e | tests/e2e/quick-match.test.mjs | Chrome |
| US2/AC3 | integration | @rust | src-tauri/src/ai_commands.rs | Redmine giả qua HTTP |
| US3/AC1 | e2e | @e2e | tests/e2e/quick-match.test.mjs | Chrome |
| US3/AC2 | e2e | @e2e | tests/e2e/quick-match.test.mjs | Chrome |
| US3/AC3 | e2e | @e2e | tests/e2e/quick-match.test.mjs | Chrome |
| EC1 ngày chỉ có việc chưa nhận ra | unit | @rust | crates/ai-bridge/src/memory.rs | – |
| EC2 không dòng nào khớp | unit | @rust | crates/ai-bridge/src/memory.rs | – |
| EC3 dòng không rõ ngày | unit | @rust | crates/ai-bridge/src/memory.rs | – |
| EC4 dòng lặp lại | unit | @rust | crates/ai-bridge/src/memory.rs | – |
| EC5 đã có logtime, việc lặp lại | unit | @rust | crates/ai-bridge/src/report.rs | – |
| EC6 rất nhiều dòng | unit | @rust, @web | crates/ai-bridge/src/report.rs, tests/unmatched.test.mjs | – |
| EC7 vừa có dòng lạ vừa nghỉ phép | unit | @rust | crates/ai-bridge/src/report.rs | – |
| EC9 nghỉ phép của ngày khác | unit | @rust | crates/ai-bridge/src/memory.rs | – |
| EC10 ngày chỉ có dòng nghỉ phép | unit | @rust, @web | crates/ai-bridge/src/memory.rs, tests/missing.test.mjs | – |
| EC11 việc lạ đã ghi tay | unit | @rust | crates/ai-bridge/src/report.rs | – |
| FR-009 AI giữ nguyên cách chia giờ | unit | @rust | src-tauri/src/ai_commands.rs | – |
| FR-008 “Điền N ngày thiếu” | e2e | @e2e | tests/e2e/quick-match.test.mjs | Chrome |
| FR-008 lối tắt trên khay | manual | – | – | `make mock`, `&tray=quick` |
| EC8 kết quả lưu từ bản cũ | integration | @rust | src-tauri/src/ai_commands.rs | SQLite thật |
| Ghi chú ở 960×620 và trong panel ngày, sáng và tối | manual | – | – | `make mock` |

Hai giới hạn để người duyệt quyết định:

- **E2E chạy trên giao diện mock trong Chrome**, không phải cửa sổ Tauri với backend Rust. Phần Rust được phủ bằng unit và
  integration. Tự động hoá cửa sổ Tauri không chạy được trên macOS (WKWebView không có WebDriver).
- **Integration dùng Redmine giả qua HTTP (Wiremock)** như các crate khác của dự án, không phải Redmine thật. Tính năng không
  đổi request nào. SQLite là thật.
