# Thiết kế: Redmine Logtime

Redmine Logtime cùng họ đen vàng với Màu Phim và Rowlens. Bản gốc của bảng màu là `DESIGN.md` của Màu Phim; app này lấy
màu từ các token đầu `src/styles.css`.

## Màu chung của cả họ

| Vai trò | Màu | Token ở đây |
| --- | --- | --- |
| Đen ngoài cùng: thanh bên, thanh trạng thái | `#0e0e0e` | `--guide-bg` |
| Nền làm việc, ô nhập | `#1a1a1a` | `--bg`, `--input-bg` |
| Bảng, thẻ, hộp thoại | `#2a2a2a` | `--surface` |
| Đầu nhóm trong thẻ | `#303030` | `--surface-2` |
| Đường chia | `#3d3d3d` | `--line` |
| Viền ô nhập | `#767676` | `--input-line` |
| Chữ chính, vòng focus | `#f2f2f2` | `--ink`, `--focus` |
| Vàng | `#ffd21f` | `--accent`, `--primary` |
| Vàng khi rê chuột | `#ffe173` | `--primary-hover` |
| Chữ trên nền vàng | `#161300` | `--primary-ink` |

## Quy tắc

- Vàng chỉ dành cho thứ đang chọn, việc chính lúc này và liên kết. Không dùng vàng để trang trí.
- Nền là xám trung tính (R = G = B), xếp lớp bằng độ sáng.
- Nút phụ là trắng trong suốt 11%, không viền. Nút đang khoá là xám, không phải vàng nhạt.
- Điều khiển bo 8px, thẻ và hộp thoại bo 12px. Phông Archivo.
- Focus bàn phím là vòng trắng, vì vàng đã nghĩa là đang chọn.

## Riêng của app này

App luôn tối, không đổi theo hệ thống. Màu trạng thái của ngày: đủ giờ xanh lá, thiếu giờ cam (không dùng vàng, để khỏi
lẫn với màu chọn), chưa log đỏ, vượt giờ xanh dương, nghỉ phép tím. Màu luôn đi kèm số giờ hoặc chữ.
