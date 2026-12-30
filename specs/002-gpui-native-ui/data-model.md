# Data Model

Kiểu dữ liệu nghiệp vụ đã có trong các crate (`Settings`, `WritePlan`, `Batch`, `Op`, `ReportAnalysis`, `Profile`, `Memory`)
giữ nguyên trường và cách tuần tự hoá. Dưới đây là phần mới hoặc đổi.

## Trên đĩa

| Dữ liệu | Thay đổi | Quy tắc |
|---|---|---|
| `settings.json` | thêm `schema` (thiếu = 1) | Ghi qua file tạm rồi đổi tên. Không đọc được hoặc `schema` lớn hơn: giữ nguyên file, chặn lưu, báo rõ (EC5) |
| `logtime.db` | `PRAGMA user_version` = 1 (đang là 0) | Lớn hơn 1: không ghi, báo cập nhật app |
| `ui-state.json` (mới) | `window {width, height, maximized}`, `gchat_space` | Hỏng thì bỏ qua và ghi lại: chỉ là tiện ích |
| `credentials` | không đổi | Keychain từ chối đọc: báo và cho thử lại, không lặng lẽ chuyển sang file (EC11) |

Bản cũ đọc được file do bản mới ghi: trường thừa trong `settings.json` bị nó bỏ qua.

## Trong bộ nhớ (`logtime-app/src/model/`, sống theo app)

| Model | Nội dung | Ai quan sát |
|---|---|---|
| Phiên | cài đặt, người dùng Redmine, có key hay không | mọi trang |
| Lịch | tháng → `MonthSummary`, trạng thái tải | lịch, khay, nhắc giờ |
| Bản nháp báo cáo | theo ô `report` hoặc `day:YYYY-MM-DD`: chữ, kết quả, lựa chọn, giờ đã sửa, mục bỏ tick | ghi logtime, khung ngày |
| Lô ghi | danh sách lô và tiến độ | lịch sử, hộp thoại ghi |
| Cập nhật | bản mới nhất, tiến độ, lỗi | thanh điều hướng, thanh trạng thái, cài đặt |
| Việc đang chạy | ghi, AI, đăng nhập Google: mỗi loại một lần | hàm quyết định thoát |

Đổi địa chỉ Redmine thì xoá mọi bản nháp, như bản cũ.

## Trạng thái của một trang

`Loading` → `Ready(dữ liệu)` | `Empty` | `Failed(câu báo, thử lại được)`. Kết quả của yêu cầu cũ không ghi đè yêu cầu mới hơn.

## Chuyển trạng thái

**Mục ghi** (`Op`): `pending` → `running` → `done` | `failed`; `failed` → `replaced`. `undone` chỉ còn ở lô cũ, bản mới chỉ hiển thị. `failed` → `pending`
khi thử lại. Mục `done` không bao giờ gửi lại. Lỗi không chắc (mất mạng, 5xx) thì tìm trên Redmine trước khi tạo.

**Hộp thoại ghi**: `Confirm` → `Running` → `Done`. Bị từ chối cả lô: ghi mới quay về `Confirm`; thử lại quay về `Done` và
giữ những gì đã ghi.

**Cửa sổ**: mở → đóng. Đóng khi nhắc đang bật và có khay: app chạy tiếp. Ngược lại: thoát. Đang ghi hoặc còn thay đổi chưa
lưu: hỏi trước.
