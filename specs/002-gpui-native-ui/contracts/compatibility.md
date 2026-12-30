# Contract: tương thích với bản 0.11

Những thứ dưới đây **không được đổi**; người dùng bản cũ dựa vào chúng.

## Dữ liệu

| Thứ | Giá trị |
|---|---|
| App id | `app.redmine-logtime.desktop` |
| Cấu hình, macOS | `~/Library/Application Support/app.redmine-logtime.desktop/` |
| Cấu hình và dữ liệu, Ubuntu | `~/.config/…/` và `~/.local/share/…/` (cùng app id) |
| Log | `~/Library/Logs/…/` hoặc `~/.local/share/…/logs/`; `redmine-logtime.log`, 2 MB, giữ 3 file |
| Keychain | service `app.redmine-logtime.desktop`, account `credentials`, JSON `{api_key?, google?}` |
| File dự phòng | `credentials.json`, quyền `0600`, thư mục `0700` |
| Khoá `kv` | `profile`, `last_report`, `day_report:YYYY-MM-DD`, `task_memory` |

## Cài đặt trên máy

| Thứ | Giá trị |
|---|---|
| macOS | `Redmine Logtime.app`, file chạy `Contents/MacOS/redmine-logtime`, tối thiểu 11.0, ký ad-hoc |
| Ubuntu | gói `redmine-logtime`, file chạy `/usr/bin/redmine-logtime` |
| Mở cùng máy | tên `Redmine Logtime`, tham số `--hidden` (LaunchAgent hoặc `~/.config/autostart`) |

## Phát hành

| File | Ghi chú |
|---|---|
| `Redmine-Logtime_X.Y.Z_macos-universal.tar.gz` | thư mục gốc trong gói là `Redmine Logtime.app` |
| `redmine-logtime_X.Y.Z_amd64.deb` | kèm thư viện ở research R7 |
| `latest.json` | `version`, `notes`, `pub_date`, `platforms.<os>-<arch>[-<bundle>] = {url, signature}` như `scripts/ci/latest-json.sh` |
| `install.sh` | cài được cả bản mới lẫn bản cũ đã phát hành |

Chữ ký: minisign bọc base64, khoá công khai lấy từ `plugins.updater.pubkey` trong `src-tauri/tauri.conf.json` (chuyển thành
hằng số trước khi xoá file). Bản mới chỉ cài file có chữ ký đúng và phiên bản lớn hơn bản đang chạy.

`X.Y.Z` của bản mới phải lớn hơn 0.11.1.
