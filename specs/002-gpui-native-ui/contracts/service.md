# Contract: giao diện ↔ lớp dịch vụ

`logtime-app` chỉ gọi `logtime-service`; không tự gọi Redmine, SQLite hay keychain. Mỗi hàm bất đồng bộ, chạy trên tokio
riêng. Lỗi trả về là `Failure { kind, message }`: `message` là câu cho người dùng, chi tiết chỉ vào log (FR-010).

| Nhóm | Việc (thay cho lệnh Tauri cũ) |
|---|---|
| Cài đặt | đọc; lưu (kiểm giờ, giờ nhắc, việc lặp lại như cũ); lưu hoặc xoá API key; thử kết nối |
| Redmine | tóm tắt tháng; hoạt động; tracker; tra và tìm issue; task con; task cha gần đây; trường bắt buộc |
| Ghi | xem trước; ghi; thử lại; tiếp tục; danh sách lô |
| Báo cáo | phân tích AI; Khớp nhanh; chia giờ; kết quả gần nhất; xoá kết quả; nhớ task; đếm, quên ghi nhớ |
| AI | chạy thử; huỷ; đọc, lưu, phân tích hồ sơ Redmine |
| Nghỉ phép | tìm trên Redmine; task cha của tháng; logtime nghỉ trong năm |
| Google Chat | trạng thái; kết nối; huỷ; ngắt; danh sách group; tin nhắn theo khoảng ngày |
| Máy | công cụ có sẵn; mở thư mục log; mở trình duyệt; mở cùng máy |
| Cập nhật | kiểm tra; tải và cài |

**Sự kiện** (qua kênh, thay cho `emit`): tiến độ từng mục ghi; tiến độ AI; tiến độ tải bản mới.

**Ràng buộc**

- Ghi, thử lại, tiếp tục: mỗi lúc một việc; việc thứ hai bị từ chối.
- Mọi lần ghi kiểm lại với giờ đang có trên Redmine trước khi gửi (FR-007).
- Không có hàm sửa, xoá hay hoàn tác logtime (FR-004).
- Cập nhật bị từ chối khi đang ghi hoặc AI đang chạy (US7/AC6).
- Agent AI giữ đúng giới hạn chỉ đọc hiện nay trong `ai-bridge` (FR-005).
