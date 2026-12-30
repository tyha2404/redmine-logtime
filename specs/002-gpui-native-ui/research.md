# Research: giao diện GPUI

Các thử nghiệm chạy ngày 2026-12-29 bằng một app thử ngoài repo (cửa sổ, khay, đóng rồi mở lại cửa sổ, thoát).

## R0. Chặn thoát từ Dock và đăng xuất (T026)

- **Decision**: thêm `applicationShouldTerminate:` vào delegate của GPUI lúc khởi động; đang ghi hoặc còn thay đổi chưa lưu
  thì trả `NSTerminateCancel` và hỏi trong cửa sổ. FR-020 giữ nguyên.
- **Rationale**: thử trên macOS 27.3 bằng app đóng gói ký ad-hoc: lệnh quit Apple event (thứ Dock và đăng xuất gửi) bị từ
  chối, app chạy tiếp; lần sau đồng ý thì thoát. GPUI không tự khai phương thức này nên thêm vào không đè gì.
- **Chưa biết**: chưa thử đăng xuất và tắt máy thật; kiểm tay ở Finish. Trên Linux không có đường này để chặn: phiên đăng
  xuất gửi tín hiệu, lô đang ghi còn lại trong Lịch sử và tiếp tục được.

## R1. GPUI trên macOS 11

- **Decision**: giữ mục tiêu 11.0 (`MACOSX_DEPLOYMENT_TARGET`, `LSMinimumSystemVersion`), kiểm trên máy thật trước khi phát hành.
- **Rationale**: build ra `minos 11.0` và chạy trên macOS 27.3. `gpui-kit` bật `runtime_shaders`, nên không dính mức 12.0 mà
  `gpui-pre-apple` dùng khi biên dịch sẵn shader.
- **Chưa biết**: chưa chạy trên macOS 11. Mức 12.0 kia cho thấy GPUI gốc nhắm từ 12 trở lên. Nếu không chạy, phải sửa FR-018
  lên 12 với sự đồng ý của người dùng.

## R2. Ubuntu 22.04

- **Decision**: hỗ trợ X11 và Wayland; build trên `ubuntu-22.04`.
- **Rationale**: build được, mở cửa sổ không lỗi trong container `arm64`: Xvfb, và Weston 9 lồng trong Xvfb, kể cả khi không
  cài `libvulkan1`. Chỉ đọc log; chưa nhìn hình vẽ ra.
- **Lưu ý**: Weston headless không có `wl_seat` làm GPUI panic lúc mở; máy có bàn phím, chuột không gặp.
- **Chưa biết**: `amd64`, GNOME thật, GPU thật, bộ gõ tiếng Việt.

### R2 bổ sung: thử app thật (T029, 2026-12-30)

- Ubuntu 22.04 `aarch64` trong Docker: app build được từ mã của nhánh.
- **Wayland** (Weston 9 lồng trong Xvfb): màn kết nối vẽ đúng, đủ dấu tiếng Việt.
- **X11 ảo (Xvfb): cửa sổ trống**, kể cả khi có compositor (`xcompmgr`), trong khi `vkcube` trên cùng màn hình ảo vẽ được.
  GPUI mở cửa sổ 32 bit. Chưa biết do GPUI hay do màn hình ảo: **phải thử trên Ubuntu X11 thật trước khi đi tiếp xa**.
- **`amd64`: chưa thử được**. `rustc` sập (SIGSEGV) khi giả lập bằng qemu trên máy `arm64`.

## R3. Biểu tượng khay

- **Decision**: `tray-icon` 0.25, Linux dùng tính năng `ksni` (không cần GTK hay appindicator).
- **Rationale**: tạo được trên macOS. Trên Linux thiếu nơi nhận khay thì `build()` trả lỗi, đúng thứ EC13 cần.
- **Alternatives**: `libappindicator` (kéo GTK 3 vào app không dùng GTK).

## R4. Đóng cửa sổ mà app vẫn chạy

- **Decision**: `QuitMode::Explicit`; đóng cửa sổ thật, mở cửa sổ mới khi cần; `on_reopen` cho Dock.
- **Rationale**: đã thử đóng rồi mở lại trên macOS, X11 và Wayland. `hide()` của GPUI không làm gì trên Linux.

## R5. Thông báo

- **Decision**: `cx.show_system_notification` của GPUI, như Màu Phim.
- **Rationale**: không thêm phụ thuộc. macOS dùng `UNUserNotificationCenter`, cần app đóng gói có bundle id và hỏi quyền.
- **Chưa biết**: hành vi với app ký ad-hoc. Kiểm tay; nếu không hiện thì dùng `notify-rust` như bản cũ.

## R6. Cập nhật trong app

- **Decision**: tự viết trong `logtime-service`, đọc đúng `latest.json`, kiểm chữ ký bằng `minisign-verify` với khoá công khai
  đang dùng. macOS: giải nén cạnh app rồi đổi chỗ bằng `rename`. Ubuntu: `pkexec dpkg -i`.
- **Rationale**: đọc mã `tauri-plugin-updater` 2.14.1 (phiên bản ghim trong `Cargo.lock`): đó đúng là hai cách nó làm, nên file phát
  hành của bản mới phải cùng tên, cùng dạng.
- **Alternatives**: thư viện cập nhật khác (phải đổi manifest hoặc khoá, bản cũ không lên được).

## R7. Gói `.deb` cho người đang ở bản cũ

- **Decision**: kèm `libxkbcommon-x11.so.0` và `libxcb-xkb.so.1` trong `/usr/lib/redmine-logtime/`, trỏ bằng RUNPATH.
  `Depends` chỉ gồm thứ mà phụ thuộc của gói cũ đã kéo về. Ghi giấy phép hai thư viện trong gói.
- **Rationale**: chỉ với phụ thuộc của bản cũ (webkit2gtk, appindicator, gtk3) thì app thiếu đúng hai thư viện này; kèm vào
  thì chạy. `dpkg -i` không tự tải phụ thuộc thiếu.
- **Chưa thử**: app thử chưa có `keyring` và `reqwest`, nên app thật có thể cần thêm thư viện; đã thử bằng `LD_LIBRARY_PATH`; RUNPATH và gói `.deb` thật cần kiểm khi đóng gói.

## R8. Ký bản phát hành

- **Decision**: giữ `scripts/ci/sign-update.sh` với `@tauri-apps/cli` ghim phiên bản, cùng secret.
- **Alternatives**: `rsign2` (bỏ được Node, nhưng phải chứng minh bản cũ nhận chữ ký của nó).

## R9. Dịch logic TypeScript

- **Decision**: logic không cần kiểu của AI vào `logtime-core`; bản nháp báo cáo vào `logtime-service::draft` (thuần), vì
  `ai-bridge` đã phụ thuộc `logtime-core`. Test trong `tests/*.test.mjs` được viết lại bằng Rust trước khi viết code.

## R10. Icon và phông

- **Decision**: chép các codicon đang dùng (CC BY 4.0, giữ ghi công) và Archivo (OFL) vào `assets/`.
