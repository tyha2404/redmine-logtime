# Feature Specification: Khớp nhanh để trống giờ của việc chưa nhận ra

**Feature Branch**: `fix/safe-writes-and-drafts`

**Created**: 2026-12-28

**Status**: Draft

**Input**: User description: "Khớp nhanh để trống giờ còn lại: khi báo cáo của một ngày còn dòng mà Khớp nhanh chưa nhận ra, hoặc có dòng nghỉ phép mà Khớp nhanh không ghi, app không lấp đủ 8h cho ngày đó. Phần giờ còn lại để trống, thẻ ngày ghi “Còn X việc chưa nhận ra” và không tô xanh như ngày đã đủ."

## User Scenarios & Testing *(mandatory)*

Hiện nay Khớp nhanh chia cả ngày 8h cho những việc nó nhận ra, kể cả khi báo cáo ngày đó còn việc khác. Thẻ ngày hiện
xanh 8h/8h, người dùng tin và ghi sai giờ, mà logtime đã ghi thì không xoá được bằng app.

Trong tài liệu này, **việc chưa nhận ra** là dòng báo cáo mà Khớp nhanh coi là công việc nhưng không khớp với việc nào đã
nhớ. **Dòng nghỉ phép** là dòng có chữ “nghỉ”. Cả hai đã được app liệt kê ở phần câu hỏi hiện nay.

### User Story 1 - Giờ của việc chưa nhận ra được để trống (Priority: P1)

Người dùng dán báo cáo một ngày có cả việc quen lẫn việc mới rồi bấm Khớp nhanh. App chỉ chia cho việc quen phần giờ của
chúng, để trống phần của việc mới, và thẻ ngày cho thấy ngày này chưa xong.

**Why this priority**: Đây là lỗi làm ghi sai giờ lên Redmine.

**Independent Test**: Khớp nhanh một báo cáo có 2 việc quen và 2 việc mới cùng ngày, xem giờ từng việc và thẻ ngày.

**Acceptance Scenarios**:

1. **US1/AC1** **Given** ngày còn trống 8h, báo cáo có 2 việc đã nhớ và 2 việc chưa nhận ra, **When** bấm Khớp nhanh,
   **Then** mỗi việc đã nhớ được 2h, ngày hiện 4h / 8h và 4h để trống.
2. **US1/AC2** **Given** kết quả ở US1/AC1, **When** xem thẻ ngày, **Then** thẻ ghi “Còn 2 việc chưa nhận ra” kèm nội dung
   các dòng đó, và tổng giờ không có màu xanh của ngày đủ.
3. **US1/AC3** **Given** mọi dòng của ngày đều nhận ra, **When** bấm Khớp nhanh, **Then** ngày được chia đủ 8h và tô xanh
   như hiện nay, không có ghi chú.
4. **US1/AC4** **Given** kết quả ở US1/AC1, **When** bỏ chọn một việc đã nhớ, **Then** việc còn lại được tối đa phần giờ
   không dành cho việc chưa nhận ra (4h), và 4h kia vẫn để trống.
5. **US1/AC5** **Given** báo cáo hai ngày, chỉ một ngày có việc chưa nhận ra, **When** bấm Khớp nhanh, **Then** chỉ ngày đó
   còn giờ trống, ngày kia vẫn đủ 8h.

---

### User Story 2 - Ngày có nghỉ phép không bị lấp đầy bằng việc (Priority: P1)

Báo cáo ghi làm nửa ngày và “nghỉ buổi sáng”. Khớp nhanh không ghi nghỉ phép, nên phải để trống phần đó và chỉ người dùng
tới Xin nghỉ.

**Why this priority**: Cùng hậu quả với story 1: đủ 8h công việc trên một ngày chỉ làm nửa buổi.

**Independent Test**: Khớp nhanh báo cáo một ngày có 1 việc quen và 1 dòng nghỉ phép.

**Acceptance Scenarios**:

1. **US2/AC1** **Given** ngày còn trống 8h, báo cáo có 1 việc đã nhớ và dòng “nghỉ buổi sáng”, **When** bấm Khớp nhanh,
   **Then** việc đó được 4h và 4h để trống.
2. **US2/AC2** **Given** kết quả ở US2/AC1, **When** xem thẻ ngày, **Then** thẻ ghi “Báo cáo có nghỉ phép, chưa ghi” và
   nhắc dùng Xin nghỉ trên Lịch tháng, tổng giờ không tô xanh.
3. **US2/AC3** **Given** nửa ngày nghỉ của ngày đó đã có trên Redmine, **When** bấm Khớp nhanh, **Then** app không để trống
   thêm lần nữa: việc đã nhớ được 4h, ngày đủ 8h và không còn nhắc nghỉ phép.

---

### User Story 3 - Người dùng tự hoàn tất ngày còn trống (Priority: P2)

Thấy ngày còn trống, người dùng tự gõ giờ, hoặc ghi phần đã đúng trước rồi xử lý phần còn lại sau.

**Why this priority**: Ngày để trống mà không có đường đi tiếp thì chỉ đổi lỗi này lấy phiền toái khác.

**Independent Test**: Từ kết quả của story 1, sửa giờ và ghi.

**Acceptance Scenarios**:

1. **US3/AC1** **Given** kết quả ở US1/AC1, **When** gõ giờ cho các việc đã nhớ tới tổng 8h, **Then** ngày tính là đủ và tô
   xanh, ghi chú việc chưa nhận ra vẫn còn.
2. **US3/AC2** **Given** kết quả ở US1/AC1, **When** ghi lên Redmine, **Then** chỉ 4h của các việc đã nhớ được ghi.
3. **US3/AC3** **Given** kết quả ở US1/AC1, **When** bấm Phân tích bằng AI, **Then** kết quả mới thay kết quả cũ, không còn
   giờ để trống do Khớp nhanh.

### Edge Cases

- **EC1** Ngày chỉ có việc chưa nhận ra, trong khi ngày khác của báo cáo có việc nhận ra: ngày đó vẫn có thẻ, 0h, kèm ghi chú.
- **EC2** Không dòng nào của cả báo cáo được nhận ra: báo lỗi như hiện nay, gợi ý Phân tích bằng AI.
- **EC3** Dòng chưa nhận ra không rõ ngày: không ngày nào bị để trống, dòng vẫn nằm trong phần câu hỏi.
- **EC4** Cùng một dòng chưa nhận ra lặp lại trong một ngày: chỉ tính một việc.
- **EC5** Ngày đã có logtime hoặc việc lặp lại: phần của chúng được trừ trước, chỉ giờ còn lại được chia cho việc đã nhớ và
  việc chưa nhận ra.
- **EC6** Rất nhiều việc chưa nhận ra: việc đã nhớ có thể nhận 0h, thẻ liệt kê 5 dòng đầu và số dòng còn lại.
- **EC7** Một ngày có cả việc chưa nhận ra lẫn dòng nghỉ phép: trừ nửa ngày nghỉ trước, rồi mới chia phần còn lại.
- **EC8** Kết quả Khớp nhanh lưu từ phiên bản cũ: mở ra bình thường, không có giờ để trống hay ghi chú mới.

- **EC9** Dòng nghỉ phép nói về ngày khác (“chiều mai em xin nghỉ”, “tuần sau nghỉ”, “nghỉ 30/10” trong báo cáo ngày 29/10):
  không để trống giờ của ngày báo cáo, dòng vẫn nằm trong phần câu hỏi.
- **EC10** Ngày chỉ có dòng nghỉ phép: không bị báo “Không có báo cáo”, nhưng việc lặp lại của ngày đó chưa được chọn sẵn, vì
  có thể người dùng nghỉ cả ngày.
- **EC11** Việc chưa nhận ra nhưng đã có logtime cùng nội dung trong ngày đó: không để trống giờ và không tính vào ghi chú.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Với mỗi ngày, Khớp nhanh MUST coi mỗi việc chưa nhận ra là một việc ngang phần với việc đã nhớ khi chia giờ, và
  để trống phần của nó.
- **FR-002**: Khi báo cáo của một ngày có dòng nghỉ phép cho chính ngày đó và ngày đó chưa có nghỉ phép trên Redmine, Khớp nhanh MUST để trống
  nửa ngày làm việc.
- **FR-003**: Phần giờ để trống MUST NOT được chia lại cho việc khác khi người dùng chọn hay bỏ chọn việc.
- **FR-004**: Thẻ ngày MUST ghi “Còn X việc chưa nhận ra” cùng nội dung các dòng (tối đa 5 dòng, rồi số còn lại), và ghi
  riêng khi báo cáo có nghỉ phép chưa ghi.
- **FR-005**: Tổng giờ của ngày MUST NOT tô xanh khi chưa đủ giờ do có phần để trống.
- **FR-006**: Người dùng MUST gõ được giờ vượt phần để trống. Giờ gõ tay được giữ nguyên.
- **FR-007**: Ngày còn phần để trống MUST vẫn ghi được, chỉ với các việc đang chọn.
- **FR-008**: Quy tắc này MUST áp dụng ở mọi chỗ dùng Khớp nhanh: trang Ghi logtime, panel ngày trên lịch, “Điền N ngày
  thiếu” và lối tắt trên khay.
- **FR-009**: Phân tích bằng AI MUST giữ nguyên cách chia giờ hiện nay.
- **FR-010**: App MUST NOT tạo logtime hay ngày nghỉ nào cho việc chưa nhận ra và dòng nghỉ phép.

### Key Entities

- **Phần để trống của ngày**: thuộc một ngày trong kết quả Khớp nhanh; gồm các dòng chưa nhận ra và việc có nghỉ phép chưa
  ghi hay không.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Khi ngày còn giờ trống, 100% ngày có việc chưa nhận ra hoặc nghỉ phép chưa ghi không hiện đủ giờ ngay sau khi Khớp nhanh.
- **SC-002**: Người dùng thấy ngày nào còn thiếu và thiếu việc gì ngay trên thẻ ngày, không cần đọc phần câu hỏi ở đầu.
- **SC-003**: Báo cáo mà mọi dòng đều nhận ra cho kết quả giống hệt trước khi có thay đổi này.

## Assumptions

- Khớp nhanh không biết việc mới tốn bao lâu, nên chia đều là phỏng đoán ít sai nhất; các việc đã nhớ hiện cũng được chia đều.
- Dòng nghỉ phép không nhắc tới ngày khác được hiểu là của ngày báo cáo, và là nghỉ nửa ngày, kể cả khi không ghi sáng hay chiều.
- Cách nhận ra việc, và cách phân biệt công việc với tiêu đề hay lời chào, không đổi.
- Chọn task cho dòng chưa nhận ra ngay trên thẻ ngày nằm ngoài phạm vi. Người dùng dùng Phân tích bằng AI hoặc ghi tay.

## Checks *(mandatory)*

- **Data and permissions**: Không thêm loại ghi nào lên Redmine. Giờ ghi ít hơn hoặc bằng trước đây, và vẫn qua bước xác nhận.
- **States**: Đang tải và lỗi không đổi. Ở cửa sổ nhỏ nhất và trong panel ngày, ghi chú xuống dòng, không bị cắt.
- **Compatibility**: Báo cáo đã lưu từ phiên bản cũ vẫn mở được (EC8). Việc đã nhớ không cần chuyển đổi.
