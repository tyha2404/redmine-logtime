# Contract: giao diện

## Khung cửa sổ

Thanh tiêu đề (Linux có menu trong đó) · thanh điều hướng dọc: Lịch tháng, Ghi logtime, Ngày nghỉ, Lịch sử ghi; chân thanh:
bản mới, người dùng, Cài đặt · nội dung · thanh trạng thái: máy chủ Redmine, bản mới, phiên bản. Cửa sổ 1280×800, tối thiểu
800×500. Tên trang, nút và câu chữ giữ như bản cũ.

## Lệnh (khai một lần trong `menus.rs`)

`Mod` là `Cmd` trên macOS, `Ctrl` trên Ubuntu.

| Lệnh | Phím |
|---|---|
| Bảng lệnh | `Mod+Shift+P` |
| Lịch tháng, Ghi logtime, Ngày nghỉ, Lịch sử ghi | `Mod+1` … `Mod+4` |
| Cài đặt | `Mod+,` |
| Tháng trước, tháng sau, hôm nay (ở Lịch) | `←`, `→`, `T` khi không ở trong ô chữ |
| Phân tích bằng AI (ở ô báo cáo) | `Mod+Enter` |
| Khớp nhanh | `Mod+Shift+Enter` |
| Lưu cài đặt | `Mod+S` |
| Đóng hộp thoại, bảng lệnh | `Esc` |
| Đóng cửa sổ | `Mod+W` |
| Thoát | `Mod+Q` |

Trong lưới ngày, phím mũi tên chuyển ngày và `Enter` mở ngày; khi lưới đang nhận phím thì `←`, `→` thuộc về lưới.

## Quy tắc mọi trang

- Đủ đang tải, trống, lỗi có **Thử lại**, có dữ liệu, và 800×500 (FR-009, DV-TEST-1).
- Một nút vàng mỗi vùng; focus là vòng trắng; trạng thái ngày luôn kèm chữ hoặc số.
- Màu lấy từ `cx.theme()`; màu trạng thái riêng của app (vượt giờ, nghỉ phép, ngày nghỉ) khai trong `theme.rs`.
  `design/theme-map.json` trỏ tới `crates/logtime-app/assets/theme.json`; `design/tokens.json` không sửa.
