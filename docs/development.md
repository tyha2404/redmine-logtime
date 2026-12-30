# Phát triển Redmine Logtime

Dành cho người chạy từ mã nguồn, đóng góp hoặc phát hành app. Người dùng chỉ cần [hướng dẫn cài đặt và sử dụng](../README.md). Quy ước đóng góp nằm trong [AGENTS.md](../AGENTS.md).

## Cấu trúc dự án

| Thư mục | Vai trò |
| --- | --- |
| `crates/logtime-app/` | App desktop bằng GPUI: trang, hộp thoại, menu, khay, thông báo |
| `crates/logtime-service/` | Mọi việc giao diện nhờ làm: đọc lịch, phân tích, ghi, cài đặt, cập nhật app |
| `crates/logtime-config/` | File cài đặt, keychain, đường dẫn và log |
| `crates/redmine-client/` | REST client: đọc Redmine, tạo task con, tạo/xóa logtime |
| `crates/logtime-core/` | Cài đặt, lịch tháng, nghỉ phép và chia giờ |
| `crates/logtime-engine/` | Ghi theo lô (SQLite), thử lại, chống trùng và hoàn tác |
| `crates/ai-bridge/` | Gọi agent CLI (Claude, Antigravity, opencode), phân tích cấu trúc Redmine và báo cáo |
| `crates/google-chat/` | Đăng nhập Google (OAuth, chỉ đọc) và lấy tin nhắn Google Chat |
| `docker/` | Redmine local và dữ liệu thử nghiệm |
| `packaging/` | Info.plist, file .desktop, giấy phép và icon để đóng gói |
| `scripts/` | Cài đặt, kiểm tra phiên bản và phát hành |
| `.github/workflows/` | CI và build bản phát hành |

`src/`, `src-tauri/` và `tests/` là bản Tauri cũ, giữ để so sánh cho tới khi bản GPUI được kiểm tay xong (FR-019 trong `specs/002-gpui-native-ui/`).

## Chuẩn bị môi trường

Cần Rust stable qua rustup. Node.js 22 chỉ cần cho test của bản Tauri cũ. Chạy các lệnh bên dưới từ thư mục gốc repo.

### macOS

Cài Xcode Command Line Tools nếu chưa có:

```bash
xcode-select --install
```

### Ubuntu

Cài các gói hệ thống dùng khi build:

```bash
sudo apt update
sudo apt install -y build-essential pkg-config cmake clang patchelf curl libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libxcb1-dev libx11-xcb-dev libfontconfig-dev libfreetype-dev libvulkan-dev libdbus-1-dev libssl-dev
```

CI build trên Ubuntu 22.04. Docker chỉ cần khi thử với Redmine local; một agent CLI đã đăng nhập (Claude, Antigravity hoặc opencode) và `uv` chỉ cần cho tính năng AI.

## Chạy ứng dụng

```bash
cargo run -p logtime-app
```

Nhập URL Redmine và API key ở màn kết nối hoặc trong **Cài đặt**. Đặt `REDMINE_LOGTIME_HOME=<thư mục>` để app dùng cài đặt, dữ liệu và log riêng, không đụng tới app đã cài. Bản chạy từ mã nguồn không có thông báo và icon Dock như app đóng gói; muốn xem những phần đó thì dùng `make install`.

## Kiểm tra trước khi gửi thay đổi

```bash
cargo test --workspace                                    # mọi test
cargo test -p logtime-app                                 # test giao diện: bấm, gõ trên cửa sổ thử
cargo clippy --workspace --all-targets -- -D warnings
scripts/redmine-test.sh && cargo test -p logtime-service --features redmine-it   # cần Docker
scripts/den-vang check                                    # chuẩn app desktop
scripts/tdd gate                                          # tất cả những thứ trên
```

Test giao diện nằm trong `crates/logtime-app/src/*_ui_tests.rs`. `Machine` (`test_support/`) dựng một máy giả: Redmine và Google bằng Wiremock, agent giả, khay giả; `Bench` bấm và đọc cửa sổ như người dùng. Ở test này đồng hồ là đồng hồ giả, còn mạng chạy thật, nên chờ bằng `bench.until`, không `sleep`.

CI chạy cùng các test này; xem [ci.yml](../.github/workflows/ci.yml).

## Thử với Redmine local

Dùng môi trường này cho thao tác ghi và hoàn tác:

```bash
docker compose -f docker/docker-compose.yml up -d
docker compose -f docker/docker-compose.yml logs -f redmine
```

Khi Redmine sẵn sàng, thoát xem log bằng `Ctrl C` rồi nạp dữ liệu:

```bash
docker compose -f docker/docker-compose.yml exec redmine bin/rails runner /seed.rb
```

Seed in API key của `dev1`. Trong app, nhập URL `http://localhost:3000` và key đó. Có thể đăng nhập web bằng `dev1` / `password123`; tài khoản quản trị mặc định là `admin` / `admin`.

Thay `YOUR_LOCAL_API_KEY` trong ví dụ bằng key local của bạn. Dữ liệu mẫu và các ví dụ sử dụng tháng 10/2026.

```bash
# Đọc thông tin người dùng và logtime
REDMINE_URL=http://localhost:3000 REDMINE_API_KEY=YOUR_LOCAL_API_KEY \
  cargo run -p redmine-client --example smoke -- 2026-10-01 2026-10-31

# Tạo task con, ghi giờ, chạy lại không trùng, hoàn tác; thử lại sau lỗi
# mạng không ghi trùng; lỗi 422; chặn ngày vượt 24h; đổi tên task rồi hoàn tác
REDMINE_URL=http://localhost:3000 REDMINE_API_KEY=YOUR_LOCAL_API_KEY \
  cargo run -p logtime-engine --example local_e2e

# Thử agent thật với Redmine local; có dùng hạn mức của agent
# (AI_AGENT=agy|opencode để đổi agent, AI_MODEL để chọn model)
REDMINE_API_KEY=YOUR_LOCAL_API_KEY cargo run -p ai-bridge --example local_ai
```

Ví dụ `local_e2e` giữ lại task con sau khi hoàn tác logtime. Dừng môi trường bằng `docker compose -f docker/docker-compose.yml down`; dữ liệu PostgreSQL vẫn được giữ trong Docker volume.

## Luồng xử lý và dữ liệu

### Ghi lên Redmine và AI

Không có hàng chờ: người dùng chỉnh kết quả (task cha, task con, giờ) rồi xác nhận trong popup; app gửi một `WritePlan` qua `write_plan`. Logtime đã ghi không bao giờ bị sửa hay xoá; `WritePlan` chỉ có thể đổi tên issue của nó (`renames`). Trước khi gửi, `plan::check_plan` kiểm tra lại phía Rust: giờ hợp lệ, có issue, task con đủ thông tin, tên mới không trống, mỗi ngày không quá 24h tính cả giờ đã có trên Redmine; `plan::refresh_renames` lấy tên hiện tại trên Redmine để hoàn tác đúng.

Mỗi lần ghi là một lô trong SQLite: mục lỗi nằm lại trong lô để `retry_batch` gửi lại, mục đã ghi không bao giờ gửi lần hai (task con dùng `key` làm khoá chống trùng). Lỗi có thể Redmine đã nhận (mất kết nối, timeout, 5xx) được đánh dấu `uncertain`; khi thử lại, app tìm logtime/task con đã có trước khi tạo. App không còn nút hoàn tác; hàm hoàn tác trong `logtime-engine` chỉ dùng cho ví dụ `local_e2e`.

App gọi agent chọn trong cài đặt (`claude -p`, `agy` hoặc `opencode run`) với `mcp-redmine` qua `uvx` và `REDMINE_READ_ONLY=1`; phần khác nhau giữa các agent nằm ở `ai-bridge::agents`. Mỗi agent chỉ có các tool đọc của mcp-redmine: tắt công cụ có sẵn (shell, file, web), không nạp MCP/plugin/hook của người dùng. agy không có cờ chọn file cấu hình nên chạy với `HOME` tạm: chỉ có server Redmine, `settings.json` cho phép đúng ba tool `mcp(redmine/…)` (ở chế độ không tương tác, việc khác như chạy lệnh, sửa file, đọc file ngoài thư mục làm việc rỗng đều bị từ chối), và một symlink tới token đăng nhập của người dùng; API key đi qua biến môi trường, không nằm trong file nào. opencode chạy với `XDG_CONFIG_HOME` tạm, chỉ chép phần provider/model từ cấu hình của người dùng, và xoá phiên sau khi chạy. Claude và agy tự ép JSON schema; với opencode, schema được ghi vào prompt và kết quả được kiểm tra khi đọc. Agent tìm cấu trúc và đề xuất công việc, không quyết định số giờ; app chia giờ theo bước 0,5 giờ cho đủ giờ mỗi ngày, trừ giờ đã có trên Redmine, giờ nghỉ và việc lặp lại (`logtime-core::recurring`). Giữ nguyên quyền đọc của AI khi thay đổi tích hợp.

Sau mỗi lần ghi từ báo cáo, app lưu “dòng báo cáo → task cha, task con” (`ai-bridge::memory`, khoá `task_memory` trong SQLite). Ghi nhớ được dùng để gợi ý trong prompt, ghi đè đề xuất của AI cho việc đã quen, và cho **Khớp nhanh** (`quick_report`): đọc ngày trong báo cáo rồi khớp dòng với ghi nhớ, không gọi AI.

### Google Chat

Người dùng lấy tin nhắn của chính mình trong một group Google Chat để đưa vào ô báo cáo. App chỉ xin quyền `chat.spaces.readonly`, `chat.messages.readonly` và `openid email`, không gửi hay sửa tin nhắn. Đăng nhập theo OAuth cho app cài trên máy: mở trình duyệt, nhận mã qua `http://127.0.0.1:<cổng ngẫu nhiên>`, đổi mã bằng PKCE. Refresh token lưu trong `credentials.json`.

Mỗi công ty tự tạo OAuth client; app không kèm client chung. Admin Google Workspace làm một lần:

1. Tạo project trên Google Cloud Console, bật **Google Chat API**.
2. Trong trang cấu hình Google Chat API, điền tên app, ảnh đại diện và mô tả (Google yêu cầu kể cả khi chỉ đọc). Không cần bật tính năng tương tác.
3. **OAuth consent screen**: chọn loại **Internal** để không cần Google xét duyệt quyền đọc tin nhắn.
4. **Credentials → Create credentials → OAuth client ID**, loại **Desktop app**. Gửi Client ID và Client secret cho nhân viên nhập vào **Cài đặt → Tài khoản → Google Chat**.

### Nghỉ phép

Mỗi loại nghỉ tương ứng một project; mỗi tháng có task cha do HR tạo. App tạo issue con cho từng ngày nghỉ và ghi giờ vào đó. **Cài đặt → Lịch & nghỉ phép → Nghỉ phép → Tìm trên Redmine** giúp tìm project, hoạt động và tên người dùng; cần **Lưu cài đặt** sau khi kiểm tra kết quả.

Seed Docker hiện dùng một issue nghỉ chung, chưa mô phỏng đầy đủ các project nghỉ và task cha theo tháng. Muốn thử toàn bộ luồng nghỉ phép, chuẩn bị thêm cấu trúc này trên Redmine local.

### Cấu hình và thông tin đăng nhập

App lưu `settings.json` và `redmine-profile.md` trong thư mục cấu hình:

- macOS: `~/Library/Application Support/app.redmine-logtime.desktop/`
- Ubuntu: `~/.config/app.redmine-logtime.desktop/`

API key và đăng nhập Google Chat nằm trong keychain của hệ điều hành (mục `app.redmine-logtime.desktop` / `credentials`; Secret Service trên Ubuntu). Máy không có keychain dùng được thì lưu `credentials.json` trong thư mục cấu hình, quyền `0600`, thư mục `0700`; file của bản cũ được chuyển vào keychain ở lần mở đầu. App ký ad-hoc nên sau mỗi bản mới macOS có thể hỏi lại quyền dùng Keychain.

Log nằm ở `~/Library/Logs/app.redmine-logtime.desktop/` (macOS) hoặc `~/.local/share/app.redmine-logtime.desktop/logs/` (Ubuntu), giữ 3 file gần nhất. Không ghi key, token hay nội dung báo cáo vào log.

Lịch sử ghi nằm trong `logtime.db` ở thư mục dữ liệu của app: trên macOS cùng đường dẫn trên, trên Ubuntu mặc định là `~/.local/share/app.redmine-logtime.desktop/`. Gỡ app bằng script vẫn giữ cấu hình và dữ liệu này.

### Icon và logo

Icon trong app là [Codicons](https://github.com/microsoft/vscode-codicons) của VS Code, để ở `crates/logtime-app/assets/icons/`; cần thêm thì chép file SVG gốc vào đó, không tự vẽ.

Logo là hình của [logo Redmine](https://github.com/edavis10/redmine_logo) (© 2009 Martin Herr, CC BY-SA 2.5) đổi sang các sắc vàng của app, trên ô đen: `packaging/icons/source.svg`. Ô theo mẫu icon macOS của Apple: 824px trong canvas 1024px, bán kính góc 185,4px (22,37%), góc liền mạch (squircle, độ mượt 60%). Bản chỉnh sửa này cũng theo CC BY-SA 2.5 (khác giấy phép MIT của mã nguồn) và phải giữ ghi công. Đổi logo: sửa `source.svg` rồi xuất lại các PNG và `icon.icns` trong `packaging/icons/`. Icon thanh menu macOS (`crates/logtime-app/assets/tray/template.png`, 44px, hình đen trên nền trong) dùng cùng hình.

## Build và cài từ mã nguồn

| Lệnh | Kết quả |
| --- | --- |
| `make build` | Build bản release, không cài |
| `make install` | Build rồi cài vào máy |
| `make uninstall` | Gỡ app, giữ cấu hình và dữ liệu |
| `./scripts/install.sh --prebuilt` | Tải và cài bản phát hành có sẵn |

`make build` tạo `Redmine Logtime.app` trên macOS hoặc file `.deb` trên Ubuntu, trong `target/publish/`. Lệnh cài tải từ GitHub sẽ chuyển sang build từ mã nguồn nếu không tìm được bản cài sẵn phù hợp.

Đóng gói như bản phát hành, trên đúng hệ điều hành: `scripts/package-macos.sh` (universal) hoặc `scripts/package-deb.sh`. Tên file, thư mục trong gói và `Depends` của `.deb` không được đổi: bản 0.11 cập nhật thẳng lên bằng các file này (xem [compatibility.md](../specs/002-gpui-native-ui/contracts/compatibility.md)).

## Phát hành

Trước khi phát hành, chạy kiểm tra và commit các thay đổi để working tree sạch. Chọn phiên bản mới theo dạng `X.Y.Z`:

```bash
make release VERSION=0.2.0
git push --follow-tags
```

Muốn có mục **Có gì mới** trong hộp cập nhật của app và trên GitHub Release, viết ghi chú (tiếng Việt, mỗi dòng một ý) vào một file ngoài repo rồi truyền vào: `NOTES_FILE=/tmp/ghi-chu.md make release VERSION=0.2.0`. Ghi chú được lưu trong tag và CI chép vào `latest.json`.

Phiên bản chỉ khai ở `[workspace.package]` trong `Cargo.toml`. `make release` đổi số đó, tạo commit cùng tag `v0.2.0`. Push tag kích hoạt [release.yml](../.github/workflows/release.yml), tạo GitHub Release gồm:

- `redmine-logtime_X.Y.Z_amd64.deb`: Ubuntu, build trên 22.04.
- `Redmine-Logtime_X.Y.Z_macos-universal.tar.gz`: app macOS cho Intel và Apple Silicon.
- `install.sh`: script cài và cập nhật.
- `latest.json`: cho nút cập nhật trong app, chỉ có khi đã cấu hình khoá ký bên dưới.

### Khoá ký cho cập nhật trong app

App kiểm tra `latest.json` của bản mới nhất và chỉ cài file có chữ ký khớp với `PUBLIC_KEY` trong `crates/logtime-service/src/update.rs`. Workflow ký file `.deb` và `.tar.gz` bằng secret của repo (**Settings → Secrets and variables → Actions**):

- `TAURI_SIGNING_PRIVATE_KEY`: nội dung file khoá bí mật (tạo bằng `npx @tauri-apps/cli signer generate -w ~/.tauri/redmine-logtime.key`).
- `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`: mật khẩu khoá. Khoá không có mật khẩu thì không tạo secret này (GitHub không cho lưu giá trị trống).

Thiếu secret thì workflow bỏ qua bước ký; bản phát hành vẫn cài và cập nhật bằng `install.sh`. Giữ khoá bí mật ngoài repo. Mất khoá thì phải tạo cặp mới, đổi khoá công khai đó, và người dùng cập nhật một lần bằng lệnh cài.

Có thể đóng gói macOS universal tại máy Mac bằng `make package-macos`; kết quả ở `target/publish/`.

App chưa được ký bằng Apple Developer ID. Script cài đặt gỡ thuộc tính quarantine của app đã tải; bản tải trực tiếp bằng trình duyệt có thể bị macOS chặn.
