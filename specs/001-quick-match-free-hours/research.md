# Research: Khớp nhanh để trống giờ của việc chưa nhận ra

## 1. Tính phần để trống ở đâu

- **Decision**: Tính một lần khi dựng kết quả, lưu vào `DayCapacity.reserved`; `plan` trừ nó khỏi giờ trống.
- **Rationale**: Giao diện chỉ gửi các việc đang chọn khi chia lại giờ. Nếu tính lại theo số việc đang chọn, bỏ chọn một việc
  sẽ làm phần để trống đổi theo, trái FR-003.
- **Alternatives considered**: Thêm việc giả vào danh sách chia giờ (phần để trống đổi khi bỏ chọn việc). Giảm thẳng
  `capacity` (thẻ ngày và việc lặp lại mất con số giờ trống thật).

## 2. Làm tròn

- **Decision**: Phần của việc chưa nhận ra làm tròn **lên** bước 0.5h.
- **Rationale**: Ví dụ 8h, 2 việc quen và 1 việc mới: để trống 3h, mỗi việc quen 2.5h. Thà thiếu còn hơn ghi dư, vì logtime
  đã ghi không xoá được.
- **Alternatives considered**: Làm tròn gần nhất, có thể ghi dư 0.25h mỗi ngày.

## 3. Thứ tự trừ

- **Decision**: Logtime đã có, nửa ngày nghỉ, việc lặp lại, rồi mới chia đều cho việc đã nhớ và việc chưa nhận ra.
- **Rationale**: EC5 và EC7. Việc lặp lại chỉ được đề xuất khi vừa phần còn lại sau nửa ngày nghỉ.

## 4. Nhận ra nghỉ phép đã ghi

- **Decision**: Ngày đã có logtime ở một project nghỉ phép trong Cài đặt thì coi như nghỉ phép đã ghi.
- **Rationale**: Cùng cách `LeaveForm` đang dùng, và dữ liệu đã được đọc sẵn.

## 5. Khoảng ngày của kết quả

- **Decision**: Khoảng ngày gồm cả ngày chỉ có dòng chưa nhận ra hoặc nghỉ phép. Ngày có dòng nghỉ phép cũng tính là đã có
  báo cáo, nên không còn bị báo “Không có báo cáo”.
- **Rationale**: EC1. Báo thiếu báo cáo cho một ngày người dùng đã ghi là nghỉ là sai.

## 6. Dòng nghỉ phép của ngày khác

- **Decision**: Dòng có “mai”, “mốt”, “hôm qua”, “tuần sau”, “tuần tới”, “tháng sau”, “tháng tới” hoặc một ngày khác ngày báo
  cáo thì không đánh dấu ngày báo cáo.
- **Rationale**: “Chiều mai em xin nghỉ ạ” là câu báo trước thường gặp. Đoán ngày nghỉ thật từ câu chữ dễ sai, nên chỉ để ở
  phần câu hỏi.

## 7. Công cụ e2e

- **Decision**: `playwright-core` lái Chrome có sẵn trên máy, chạy bằng `node --test`, tự mở Vite ở chế độ mock.
- **Rationale**: Bản core không tải trình duyệt; runner `node` đã được `scripts/tdd` hỗ trợ. Máy Ubuntu của GitHub Actions có
  sẵn Chrome.
- **Alternatives considered**: `@playwright/test` (thêm một runner và bản tải trình duyệt). Tự viết trình lái Chrome (phải tự
  bảo trì). `tauri-driver` (không chạy trên macOS).
