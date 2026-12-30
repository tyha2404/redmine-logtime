# Thiết kế: Redmine Logtime

Redmine Logtime cùng họ đen vàng với Màu Phim và Rowlens. Bản gốc của bảng màu là `DESIGN.md` của Màu Phim; app này lấy
màu từ `crates/logtime-app/assets/theme.json` và `crates/logtime-app/src/theme.rs` (màu trạng thái của ngày). App Tauri cũ dùng cùng màu qua
token trong `src/styles.css`.

## Màu chung của cả họ

| Vai trò | Màu | Khoá trong `theme.json` |
| --- | --- | --- |
| Đen ngoài cùng: thanh bên, thanh trạng thái | `#0e0e0e` | `sidebar.background` |
| Nền làm việc, ô nhập | `#1a1a1a` | `background` |
| Bảng, thẻ, hộp thoại | `#2a2a2a` | `popover`, `muted` |
| Đầu nhóm trong thẻ | `#303030` | chỉ app Tauri cũ |
| Đường chia | `#3d3d3d` | `border` |
| Viền ô nhập | `#767676` | `input.border` |
| Chữ chính, viền của ô đang focus (bình thường `#767676`, không có vòng ngoài) | `#f2f2f2` | `foreground`, `ring` |
| Vàng | `#ffd21f` | `primary`, `link` |
| Vàng khi rê chuột | `#ffe173` | `primary.hover` |
| Chữ trên nền vàng | `#161300` | `primary.foreground` |

## Quy tắc

- Vàng chỉ dành cho thứ đang chọn, việc chính lúc này và liên kết. Không dùng vàng để trang trí.
- Nền là xám trung tính (R = G = B), xếp lớp bằng độ sáng.
- Nút phụ là trắng trong suốt 11%, không viền. Nút đang khoá là xám, không phải vàng nhạt.
- Điều khiển bo 8px, thẻ và hộp thoại bo 12px. Phông Archivo.
- Focus bàn phím là vòng trắng, vì vàng đã nghĩa là đang chọn.

## Riêng của app này

App luôn tối, không đổi theo hệ thống. Màu trạng thái của ngày: đủ giờ xanh lá, thiếu giờ cam (không dùng vàng, để khỏi
lẫn với màu chọn), chưa log đỏ, vượt giờ xanh dương, nghỉ phép tím. Màu luôn đi kèm số giờ hoặc chữ.

## Chuyển động

Ngắn và có việc, đặt trong `crates/logtime-app/src/motion.rs`: thứ mới hiện thì mờ dần vào (180 ms), thanh giờ và ô ngày chạy
tới mức của nó (240 ms, các ngày nối nhau), khung chờ nhịp sáng. Không chặn thao tác; hệ thống bật giảm chuyển động thì hiện ngay.
