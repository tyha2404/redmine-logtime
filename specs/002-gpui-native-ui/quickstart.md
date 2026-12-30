# Quickstart: kiểm tra bản GPUI

Các lệnh có nhãn *(sau khi làm)* dùng file mà bước implement sẽ tạo.

## Chuẩn bị

```sh
export PATH="$HOME/.cargo/bin:$PATH"
docker compose -f docker/docker-compose.yml up -d
docker compose -f docker/docker-compose.yml exec redmine bin/rails runner /seed.rb   # in API key của dev1
```

Ubuntu cần thêm gói build: `build-essential pkg-config cmake clang libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev
libxcb1-dev libx11-xcb-dev libfontconfig-dev libfreetype-dev libssl-dev libvulkan-dev libdbus-1-dev`.

## Chạy và test *(sau khi làm)*

```sh
cargo run -p logtime-app
scripts/tdd suites
cargo test --workspace
cargo test -p logtime-app                      # e2e giao diện
cargo clippy --workspace --all-targets -- -D warnings
scripts/den-vang check
scripts/tdd gate
scripts/package-macos.sh                       # hoặc scripts/package-deb.sh trên Ubuntu
```

## Kiểm bằng tay

Sao lưu thư mục cấu hình thật trước. Thao tác ghi chỉ thử trên Redmine Docker.

1. **Cập nhật từ bản cũ (US7/AC10)**: cài 0.11.1, kết nối, bật Mở cùng máy. Phát hành thử bản mới lên một repo thử, bấm cập
   nhật trong app cũ. Mong đợi: app mới mở, không hỏi lại địa chỉ, lịch sử còn, Mở cùng máy còn hiệu lực. Làm trên cả hai hệ.
2. **Ubuntu (US6/AC7)**: phiên Wayland và X11; menu trong cửa sổ, phím `Ctrl`, biểu tượng khay, thông báo.
3. **macOS**: menu hệ thống, khay theo sáng và tối, thông báo với app ký ad-hoc, hỏi quyền Keychain.
4. **Gõ tiếng Việt**: Telex và VNI ở ô báo cáo và ô tìm task; `Enter` khi đang ghép chữ không gửi đi.
5. **Dịch vụ thật**: đăng nhập Google Chat; **Chạy thử** với Claude, Antigravity, opencode.
6. **macOS 11** (trước khi phát hành): mở app, vào Lịch tháng.
   **SC-001**: trên máy đã có dữ liệu, đo từ lúc mở app tới lúc thấy lịch: không quá 3 giây.
7. **Thoát từ Dock hoặc đăng xuất máy khi đang ghi**: mở lại, Lịch sử có **Tiếp tục ghi phần còn lại**.
8. **Giao diện**: so từng trang với `docs/images/`.

## Kết quả mong đợi

Mọi lệnh test đạt; `den-vang check` không báo lỗi; mục nào chưa kiểm tay được ghi rõ trong báo cáo cuối.
