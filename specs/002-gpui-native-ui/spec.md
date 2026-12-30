# Feature Specification: Giao diện gốc của máy cho Redmine Logtime

**Feature Branch**: `002-gpui-native-ui`

**Created**: 2026-12-29

**Status**: Draft (sửa 2026-12-29 sau analyze: bỏ hoàn tác, bổ sung hành vi bản cũ)

**Input**: User description: "Dựa vào den-vang và sdd-tdd, hãy build lại UI của dự án bằng GPUI. System design giống dự án mau-phim."

## User Scenarios & Testing *(mandatory)*

Bản hiện tại là một trang web chạy trong khung cửa sổ. Bản mới là app gốc của máy, mở nhanh hơn, có thanh menu và phím tắt
như app macOS, và dùng chung bộ chuẩn giao diện đen vàng với Màu Phim và Rowlens. Người dùng không được mất gì: cùng việc,
cùng cài đặt, cùng lịch sử ghi, cùng các ràng buộc an toàn khi ghi lên Redmine.

Trong tài liệu này, **bản cũ** là app hiện tại (giao diện web, bản 0.11.x), **bản mới** là app dựng lại, và **lô ghi** là
một lần ghi lên Redmine mà người dùng đã xác nhận, gồm các logtime mới, task con mới và các lần đổi tên task.

### User Story 1 - Kết nối lần đầu và xem Lịch tháng (Priority: P1)

Tôi mở bản mới, nhập địa chỉ Redmine và API key, rồi thấy Lịch tháng với số giờ từng ngày. Nếu đã dùng bản cũ, tôi không phải
nhập lại gì: app mở thẳng vào Lịch tháng.

**Why this priority**: Không có kết nối và lịch thì mọi trang khác không có gì để làm. Đây cũng là chỗ bản mới chứng minh nó
đọc đúng cài đặt, khoá API và dữ liệu của bản cũ.

**Independent Test**: Mở bản mới trên máy đã dùng bản cũ, rồi trên máy mới tinh với một Redmine giả; so lịch với bản cũ.

**Acceptance Scenarios**:

1. **US1/AC1** **Given** máy chưa có cài đặt, **When** tôi mở app, **Then** tôi thấy màn kết nối với ô địa chỉ, ô API key và nút
   kết nối; chưa có trang nào khác dùng được.
2. **US1/AC2** **Given** địa chỉ và key đúng, **When** tôi bấm kết nối, **Then** app báo tên người dùng Redmine trả về, lưu key
   vào chỗ an toàn của máy và mở Lịch tháng.
3. **US1/AC3** **Given** địa chỉ hoặc key sai, hoặc Redmine không trả lời, **When** tôi bấm kết nối, **Then** tôi thấy câu nói rõ
   nên kiểm tra gì (địa chỉ, key, mạng, chứng chỉ tự ký), ô đã gõ còn nguyên, và nút thử lại.
4. **US1/AC4** **Given** máy đã dùng bản cũ với cài đặt, key và lịch sử ghi, **When** tôi mở bản mới, **Then** app vào thẳng Lịch
   tháng, đúng Redmine cũ, không hỏi lại địa chỉ hay key.
5. **US1/AC5** **Given** Lịch tháng của một tháng, **When** tôi nhìn từng ngày, **Then** mỗi ngày có số giờ đã log và màu trạng
   thái giống bản cũ (đủ, thiếu, chưa log, vượt giờ, nghỉ phép), luôn kèm số giờ hoặc chữ, không chỉ màu.
6. **US1/AC6** **Given** Lịch tháng, **When** tôi chọn một ngày, **Then** tôi thấy các logtime đã có của ngày đó (dự án, task cha,
   task, số giờ) và các nút việc tiếp theo: ghi tay, ghi việc lặp lại, xin nghỉ, đổi tên task.
7. **US1/AC7** **Given** Lịch tháng, **When** tôi đổi sang tháng khác, **Then** lịch tải tháng đó và hiện trạng thái đang tải,
   không hiện "trống" trong lúc chờ.
8. **US1/AC8** **Given** Lịch tháng, **When** tôi nhìn phần tổng hợp, **Then** tôi thấy tổng giờ theo tuần và theo tháng, số giờ
   còn thiếu, nghỉ phép, như bản cũ; bấm vào số còn thiếu thì tới ngày thiếu giờ đầu tiên, và tôi nhảy được tới tháng bất kỳ
   hoặc về hôm nay.
9. **US1/AC9** **Given** màn kết nối, **When** tôi bỏ trống địa chỉ hoặc key, hay gõ địa chỉ thiếu `https://`, **Then** app chỉ đúng ô còn thiếu, tự thêm `https://`, bỏ dấu `/` cuối; có nút **Mở cài đặt đầy đủ**.
10. **US1/AC10** **Given** một ngày đã đủ giờ, **When** tôi chọn nó, **Then** tôi chỉ xem được, không có nút ghi hay xin nghỉ; ngày nghỉ và ngày lễ không có **Xin nghỉ ngày này**.
11. **US1/AC11** **Given** Lịch tháng, **When** tôi bấm **Làm mới**, **Then** tháng được tải lại; thanh trạng thái cho thấy máy chủ Redmine và phiên bản, thanh điều hướng cho thấy tôi là ai.
12. **US1/AC12** **Given** Lịch tháng, **When** một ngày đã có logtime, **Then** ô ngày được tô màu trạng thái dâng từ đáy theo phần giờ đã log so với định mức (4/8h là nửa ô, đủ hoặc vượt giờ là đầy ô), như bản cũ; ngày chưa log chỉ có nền ám đỏ nhạt; chữ trên nền màu vẫn đủ tương phản.
13. **US1/AC13** **Given** app đang chạy, **When** một trang, thẻ, lời báo hay form hiện ra, giờ của ngày đổi, hoặc dữ liệu đang tải, **Then** nó hiện bằng chuyển động ngắn như bản cũ (mờ dần, ô ngày dâng lên lần lượt, thanh giờ chạy tới mức mới, khung chờ nhịp sáng), mỗi phần không quá 260 ms và không chặn thao tác; hệ thống bật giảm chuyển động thì mọi thứ hiện ngay.
14. **US1/AC14** **Given** cửa sổ rộng, **When** tôi mở một trang, **Then** các phần trải hết chỗ trống thay vì co theo nội dung: số liệu tháng dài bằng lưới lịch, ô báo cáo và thẻ Cài đặt cao tới cuối trang, ô chọn và ô nhập rộng hết cột; ở 800×500 vẫn không có gì bị đẩy ra ngoài.

---

### User Story 2 - Ghi logtime từ báo cáo, duyệt trước khi ghi (Priority: P1)

Tôi dán báo cáo công việc (hoặc lấy từ Google Chat), nhờ AI phân tích hoặc bấm Khớp nhanh, sửa kết quả theo từng ngày, rồi xác
nhận trong hộp thoại trước khi app ghi lên Redmine.

**Why this priority**: Đây là việc app sinh ra để làm, và là chỗ ghi sai gây hại nhất: logtime đã ghi không sửa và không
xoá được bằng app.

**Independent Test**: Dán một báo cáo hai ngày vào Redmine local, phân tích, sửa một dòng, ghi, rồi xem lịch và lịch sử.

**Acceptance Scenarios**:

1. **US2/AC1** **Given** trang Ghi logtime, **When** tôi dán báo cáo và bấm phân tích bằng AI, **Then** tôi thấy tiến trình, có
   thể sang trang khác trong lúc chờ, và khi quay lại vẫn thấy tiến trình hoặc kết quả.
2. **US2/AC2** **Given** kết quả phân tích, **When** tôi xem, **Then** việc được chia theo ngày, mỗi việc có task cha, task con, số
   giờ, ô chọn ghi hay bỏ, và tôi sửa được giờ, bỏ chọn được, đổi task cha hoặc task con được (áp cho việc đó ở mọi ngày).
3. **US2/AC3** **Given** kết quả đã sửa, **When** tôi bấm ghi, **Then** hộp thoại xác nhận liệt kê đúng những gì sẽ tạo (logtime,
   task con mới, đổi tên task), tôi phải tick xác nhận khi có task con mới, và app không ghi gì trước khi tôi bấm **Ghi ngay**.
4. **US2/AC4** **Given** hộp thoại xác nhận, **When** tôi bấm **Ghi ngay**, **Then** nút bị khoá, mỗi mục hiện đã ghi hay lỗi, và
   bấm đúp hoặc Enter hai lần không tạo logtime thứ hai.
5. **US2/AC5** **Given** một lô có mục lỗi, **When** tôi bấm **Thử lại phần lỗi**, **Then** chỉ mục lỗi được gửi lại; mục đã ghi
   không bao giờ gửi lần hai, kể cả khi lần trước mất kết nối giữa chừng.
6. **US2/AC6** **Given** app đã nhớ task của các báo cáo trước, **When** tôi bấm **Khớp nhanh**, **Then** các dòng quen được khớp
   không cần AI, dòng chưa nhận ra được liệt kê và phần giờ của chúng để trống, như spec `001-quick-match-free-hours`.
7. **US2/AC7** **Given** Google Chat đã kết nối, **When** tôi bấm lấy từ Google Chat và chọn group, **Then** tin nhắn của chính
   tôi trong các ngày đó vào ô báo cáo; app không gửi hay sửa tin nhắn nào.
8. **US2/AC8** **Given** một ngày đã đủ giờ trên Redmine, **When** kết quả có việc cho ngày đó, **Then** app không cho ghi vượt
   24 giờ của ngày, kể cả tính giờ đã có trên Redmine.
9. **US2/AC9** **Given** tháng có ngày thiếu giờ và Google Chat đã kết nối, **When** tôi bấm **Điền N ngày thiếu**, **Then** app
   lấy tin của các ngày đó và sáng hôm sau, Khớp nhanh, rồi cho duyệt và ghi một lần; ngày không có tin được liệt kê để tự nhập.
10. **US2/AC10** **Given** một ngày còn thiếu giờ, **When** tôi ghi tay vào một issue hoặc tạo task con mới, **Then** tôi tìm
    được issue theo số hoặc tên, điền được các trường Redmine bắt buộc, và app hỏi xác nhận trước khi ghi.
11. **US2/AC11** **Given** có việc lặp lại chưa ghi trong tháng, **When** tôi bấm **Ghi N việc lặp lại**, **Then** mọi ngày còn
    thiếu được chọn sẵn, tôi bỏ chọn theo ngày hoặc theo việc, rồi xác nhận một lần.
12. **US2/AC12** **Given** tôi vừa ghi từ kết quả phân tích, **When** ghi xong hoặc mở lại app, **Then** mục đã ghi bị khoá và không nằm trong lần ghi sau, bản phân tích đã lưu bị bỏ, hết việc thì kết quả đóng lại, và tôi thấy báo đã ghi mấy logtime.
13. **US2/AC13** **Given** một mục bị Redmine từ chối, **When** tôi sửa rồi ghi lại từ kết quả hay từ form, **Then** mục mới thay mục lỗi, nên **Thử lại** ở Lịch sử không ghi nó lần nữa.
14. **US2/AC14** **Given** tôi đang gõ báo cáo, sửa kết quả hay điền form, **When** chuyển trang hoặc chọn ngày khác rồi quay lại, **Then** mọi thứ còn nguyên; đổi sang địa chỉ Redmine khác thì các bản nháp bị bỏ.
15. **US2/AC15** **Given** kết quả phân tích, **When** tôi đổi task của một việc, **Then** tôi chọn được hoạt động cho nó hoặc để mặc định; hoạt động dành cho nghỉ phép không có trong danh sách.
16. **US2/AC16** **Given** kết quả phân tích, **When** tôi bấm **Chọn tất cả**, **Bỏ chọn tất cả** hoặc bỏ các việc chưa có task cha, **Then** các ô đổi theo, và giờ của những việc còn lại giữ nguyên khi bỏ việc chưa có task cha.
17. **US2/AC17** **Given** đang có kết quả, **When** tôi bấm **Bỏ kết quả**, **Then** kết quả và bản đã lưu bị bỏ, chữ báo cáo còn nguyên.
18. **US2/AC18** **Given** kết quả phân tích, **When** có ngày không có báo cáo, câu AI cần hỏi, việc đã log từ trước hay ngày chưa tới, **Then** app nói rõ từng thứ, không tự điền ngày thiếu báo cáo và để việc lặp lại của ngày đó bỏ tick.
19. **US2/AC19** **Given** kết quả phân tích, **When** tôi gõ giờ, **Then** dấu phẩy được hiểu, giờ làm tròn tới 0,25, 0 là không ghi; mỗi ngày hiện tổng so với định mức, giờ đã có trên Redmine và cảnh báo vượt, thiếu, hay ghi vào ngày nghỉ.
20. **US2/AC20** **Given** kết quả phân tích, **When** tôi xem một việc, **Then** tôi thấy độ tin cậy của AI hoặc nhãn **Đã nhớ**, lý do chọn task cha và vấn đề cần xem lại; chưa phân tích cấu trúc Redmine thì app nhắc nên làm.
21. **US2/AC21** **Given** AI đang chạy, **When** tôi nhìn khung tiến trình, **Then** tôi thấy thời gian đã chạy, các lần đọc Redmine và nút **Huỷ**.
22. **US2/AC22** **Given** ô chọn task, **When** tôi gõ không dấu hoặc `#số`, **Then** danh sách lọc đúng, có task cha đã log gần đây, ô **Task cha** chỉ hiện task gốc, và chọn được bằng ↑ ↓ Enter, đóng bằng Esc.
23. **US2/AC23** **Given** hộp thoại ghi, **When** tôi bấm **Xem request sẽ gửi**, **Then** tôi thấy đúng những gì sẽ gửi; đang ghi thì không đóng được, xong thì có **Xem lịch sử ghi**.
24. **US2/AC24** **Given** form ghi tay, **When** số issue, số giờ, hoạt động, tên task con hay tracker thiếu hoặc sai, **Then** app nói đúng chỗ sai; giờ mặc định là phần còn trống và hoạt động nghỉ phép không được mời.
25. **US2/AC25** **Given** hộp lấy tin Google Chat, **When** tôi chọn khoảng ngày (có khoảng nhanh, tối đa 62 ngày), bỏ tick tin hay bấm **Tải lại**, **Then** danh sách theo đúng lựa chọn và group đã chọn được nhớ; chưa kết nối thì có nút mở Cài đặt.

---

### User Story 3 - Lịch sử, thử lại và đổi tên task (Priority: P2)

Tôi xem mọi lần ghi, thử lại phần lỗi, tiếp tục lô bị gián đoạn, và đổi tên một task đã log. App không có nút hoàn
tác (`US3/AC3` cũ đã bỏ: bản hiện tại không có).

**Why this priority**: Là lưới an toàn của story 2, nhưng chỉ có việc để làm sau khi đã ghi.

**Independent Test**: Ghi một lô có mục lỗi và một lần đổi tên, mở Lịch sử, thử lại mục lỗi, rồi xem Redmine.

**Acceptance Scenarios**:

1. **US3/AC1** **Given** đã có vài lô ghi, **When** tôi mở Lịch sử ghi, **Then** tôi thấy mọi lô, từng mục và trạng thái của nó, lô
   mới nhất ở trên.
2. **US3/AC2** **Given** một lô có mục lỗi, **When** tôi bấm thử lại, **Then** hành vi giống US2/AC5.
4. **US3/AC4** **Given** Lịch tháng, **When** tôi chọn một logtime đã có và đổi tên task của nó, **Then** app hỏi xác nhận, chỉ tên
   task đổi, số giờ không đổi, và việc này nằm trong Lịch sử ghi.
5. **US3/AC5** **Given** logtime đã ghi (kể cả nghỉ phép), **When** tôi tìm cách sửa giờ, xoá hoặc hoàn tác nó, **Then** app không có nút
   nào làm việc đó; logtime nghỉ phép cũng không cho đổi tên.
6. **US3/AC6** **Given** một lô bị gián đoạn giữa chừng (app tắt, mất điện), **When** tôi mở Lịch sử, **Then** lô được đánh dấu
   gián đoạn và **Tiếp tục ghi phần còn lại** chỉ ghi những mục chưa ghi.
7. **US3/AC7** **Given** trang Lịch sử ghi, **When** dữ liệu đang đọc hoặc đọc hỏng, **Then** tôi thấy đang tải, hoặc câu báo kèm **Thử lại**; lô cũ có mục **đã hoàn tác** hay **chuyển sang lần ghi sau** vẫn hiện đúng.
8. **US3/AC8** **Given** một lô có task con bị Redmine từ chối vì thiếu trường, **When** tôi mở lô, **Then** tôi thấy lỗi từng mục, địa chỉ Redmine đã ghi, và phải điền trường còn thiếu rồi mới thử lại được.

---

### User Story 4 - Xin nghỉ phép và xem Ngày nghỉ (Priority: P2)

Tôi chọn một ngày làm việc, xin nghỉ cả ngày hoặc nửa ngày, và xem còn bao nhiêu ngày nghỉ trong năm.

**Why this priority**: Việc ít làm hơn ghi giờ nhưng có luồng riêng với task cha do HR tạo.

**Independent Test**: Xin nghỉ một ngày trên Redmine local đã dựng cấu trúc nghỉ, rồi xem trang Ngày nghỉ.

**Acceptance Scenarios**:

1. **US4/AC1** **Given** cài đặt nghỉ phép đã đủ, **When** tôi chọn ngày làm việc và bấm xin nghỉ, **Then** app hiện loại nghỉ, số
   giờ và những gì sẽ tạo, rồi chỉ ghi sau khi tôi xác nhận.
2. **US4/AC2** **Given** cài đặt nghỉ phép chưa đủ, **When** tôi bấm xin nghỉ, **Then** app nói còn thiếu gì và đưa tôi tới chỗ
   điền trong Cài đặt.
3. **US4/AC3** **Given** trang Ngày nghỉ, **When** tôi mở, **Then** tôi thấy số ngày nghỉ đã dùng và còn lại trong năm, theo
   từng loại. Chưa cài loại nghỉ thì trang nói cách cài và có nút mở Cài đặt; có nút **Làm mới**.
4. **US4/AC4** **Given** ngày lễ, ngày không làm việc, hoặc ngày đã nghỉ đủ, **When** tôi xin nghỉ, **Then** app nói lý do và
   không cho ghi; ngày đã nghỉ nửa buổi chỉ xin thêm được nửa còn lại; vượt số ngày phép trong năm thì có cảnh báo.
5. **US4/AC5** **Given** form xin nghỉ, **When** tôi chọn loại nghỉ và cả ngày, buổi sáng hoặc buổi chiều, **Then** tên issue đổi theo và sửa được, tôi thấy số ngày còn lại và task cha của tháng, hoặc lý do không tìm được.

---

### User Story 5 - Cài đặt, việc lặp lại và AI (Priority: P2)

Tôi chỉnh cài đặt: tài khoản, lịch và nghỉ phép, việc lặp lại, agent AI, Google Chat, nhắc log giờ. Tôi không bị mất thay đổi
khi lỡ chuyển trang.

**Why this priority**: Mọi story trên đọc cài đặt; phần này cũng là chỗ khoá và tài khoản được lưu.

**Independent Test**: Đổi vài cài đặt, chuyển trang giữa chừng, lưu, đóng và mở lại app.

**Acceptance Scenarios**:

1. **US5/AC1** **Given** Cài đặt đang mở, **When** tôi sửa một ô rồi chuyển trang, **Then** app hỏi ở lại, bỏ thay đổi hay lưu rồi
   chuyển; Esc là ở lại.
2. **US5/AC2** **Given** cài đặt đã lưu, **When** tôi đóng và mở lại app, **Then** mọi giá trị còn nguyên.
3. **US5/AC3** **Given** phần AI, **When** tôi chọn agent (Claude, Antigravity, opencode) và bấm chạy thử, **Then** app báo agent
   dùng được hay cần đăng nhập, bằng câu nói rõ việc làm tiếp.
4. **US5/AC4** **Given** phần việc lặp lại, **When** tôi khai báo một việc (issue, giờ, các ngày trong tuần), **Then** việc đó có
   sẵn ở mỗi ngày tương ứng khi phân tích hoặc Khớp nhanh, như bản cũ. Khi việc lặp lại hằng ngày chiếm hơn nửa định mức, app cảnh báo.
5. **US5/AC5** **Given** phần Google Chat, **When** tôi nhập Client ID và secret rồi kết nối, **Then** app mở trình duyệt để đăng
   nhập, chỉ xin quyền đọc, và hiện trạng thái đã kết nối hoặc cách thử lại.
6. **US5/AC6** **Given** Cài đặt, **When** tôi bấm mở thư mục log, **Then** thư mục log mở ra; file log không có key, token hay
   nội dung báo cáo.
7. **US5/AC7** **Given** phần AI, **When** tôi bấm phân tích cấu trúc Redmine hoặc sửa ghi chú cho AI, **Then** kết quả và ghi chú
   được lưu và dùng cho lần phân tích báo cáo sau, như bản cũ.
8. **US5/AC8** **Given** app đã nhớ task hoặc đã lưu API key, **When** tôi bấm quên hết ghi nhớ hoặc xoá API key, **Then** app
   hỏi hoặc báo rõ kết quả như bản cũ, và không đụng gì trên Redmine.
9. **US5/AC9** **Given** trang Cài đặt, **When** cài đặt hay danh sách từ Redmine đang đọc hoặc đọc hỏng, **Then** tôi thấy đang tải, hoặc câu báo kèm **Thử lại**, và form đã gõ không mất.
10. **US5/AC10** **Given** tôi nhập ngày lễ dạng `2026-09-02` hoặc `02/09/2026`, **When** có ngày không có thật, không chọn ngày làm việc nào, hay số giờ sai, **Then** app không lưu, mở đúng nhóm và nói chỗ sai.
11. **US5/AC11** **Given** phần Nghỉ phép, **When** tôi bấm **Tìm trên Redmine**, **Then** các loại nghỉ và tên của tôi được điền vào form, tôi sửa được số ngày mỗi năm và hoạt động từng loại, và chỉ giữ sau khi lưu.
12. **US5/AC12** **Given** phần AI, **When** agent hay `uvx` chưa cài, hoặc tôi đổi agent mà chưa lưu, **Then** tôi thấy lệnh cài, nút chạy thử khoá tới khi lưu; gợi ý tracker từ phân tích cấu trúc áp được bằng **Dùng gợi ý**.
13. **US5/AC13** **Given** cấu hình Claude trên máy bị từ chối API key, **When** tôi chạy thử hoặc phân tích, **Then** app thử lại bằng tài khoản claude.ai, được thì nhớ lựa chọn đó, không được thì nói tôi đăng nhập bằng `/login`.
14. **US5/AC14** **Given** trang Cài đặt, **When** cửa sổ rộng, **Then** các thẻ trải hết chiều rộng trang thành hai cột như bản cũ; cửa sổ hẹp thì còn một cột, không có gì bị đẩy ra ngoài.

---

### User Story 6 - Làm nhanh bằng bàn phím, menu và cửa sổ nhỏ (Priority: P2)

Tôi chuyển trang, mở Cài đặt, ghi và đóng hộp thoại mà tay không rời bàn phím, và app vẫn dùng được khi thu cửa sổ nhỏ.

**Why this priority**: Là lý do chính của giao diện gốc, và chỉ có ích khi các việc ở story 1 tới 5 đã chạy.

**Independent Test**: Chỉ dùng bàn phím để đi từ Lịch tháng sang Ghi logtime, dán báo cáo, phân tích, và mở rồi đóng hộp thoại ghi.

**Acceptance Scenarios**:

1. **US6/AC1** **Given** app đang mở, **When** tôi bấm phím tắt chuẩn (bảng lệnh, cài đặt, đóng hộp thoại, thoát), **Then** app làm
   đúng việc đó; phím, menu và bảng lệnh lấy từ cùng một nguồn nên không lệch nhau.
2. **US6/AC2** **Given** app đang mở, **When** tôi bấm phím tắt chuyển tới từng trang (Lịch tháng, Ghi logtime, Ngày nghỉ, Lịch
   sử, Cài đặt), **Then** đúng trang đó hiện ra và nút đang chọn của thanh điều hướng đổi theo.
3. **US6/AC3** **Given** cửa sổ ở 800×500, **When** tôi mở từng trang, **Then** mọi nút chính vẫn nằm trong khung; chỉ vùng danh
   sách hoặc nội dung cuộn, không cuộn cả trang.
4. **US6/AC4** **Given** một hộp thoại hoặc bảng lệnh đang mở, **When** tôi bấm Esc, **Then** nó đóng, và phím tắt chạy tiếp ngay mà
   không phải bấm chuột vào đâu.
5. **US6/AC5** **Given** một nút chỉ có hình, **When** tôi rê chuột vào, **Then** tôi thấy tên và phím tắt của nó.
6. **US6/AC6** **Given** một task có tên rất dài, **When** nó nằm trong danh sách, **Then** tên bị rút gọn và các nút của hàng đó
   vẫn thấy.
7. **US6/AC7** **Given** app trên Ubuntu, **When** tôi nhìn cửa sổ, **Then** menu nằm ngay trong cửa sổ, phím tắt dùng Ctrl thay
   cho Cmd, và app chạy được trên cả Wayland và X11.

---

### User Story 7 - Nhắc cuối ngày, biểu tượng thanh menu/khay và cập nhật (Priority: P3)

Tôi để app chạy nền, 17:30 ngày làm việc thì được nhắc nếu thiếu giờ, mở nhanh việc ghi hôm nay từ biểu tượng của app, và biết
khi có bản mới.

**Why this priority**: Tiện cho thói quen hằng ngày nhưng không chặn việc ghi giờ; làm sau cùng.

**Independent Test**: Đặt giờ nhắc gần hiện tại với một ngày còn thiếu giờ, rồi xem thông báo và đường vào việc ghi hôm nay.

**Acceptance Scenarios**:

1. **US7/AC1** **Given** nhắc đã bật và hôm nay là ngày làm việc còn thiếu giờ, **When** tới giờ nhắc, **Then** máy báo số giờ còn
   thiếu; ngày đủ giờ hoặc ngày nghỉ thì không báo.
2. **US7/AC2** **Given** nhắc đã tắt, **When** tới giờ nhắc, **Then** không có thông báo nào.
3. **US7/AC3** **Given** biểu tượng thanh menu/khay, **When** tôi mở menu của nó, **Then** tôi thấy giờ hôm nay và số giờ tuần còn
   thiếu, cùng các mục **Ghi logtime hôm nay…**, **Khớp nhanh từ Google Chat**, **Mở Redmine Logtime**, **Thoát**; app vẫn hỏi
   xác nhận trước khi ghi, và số giờ tự làm mới định kỳ cũng như sau khi ghi.
4. **US7/AC4** **Given** có bản mới, **When** app tự kiểm tra (lúc mở và vài giờ một lần) hoặc tôi bấm **Kiểm tra bản cập nhật**,
   **Then** tôi được báo một lần, thấy dấu báo ở thanh điều hướng và thanh trạng thái, và xem được mục Có gì mới.
5. **US7/AC5** **Given** hộp thoại có bản mới, **When** tôi bấm **Cập nhật và khởi động lại**, **Then** tôi thấy tiến độ tải, app
   chỉ cài file có chữ ký hợp lệ rồi tự khởi động lại, cài đặt và đăng nhập còn nguyên.
6. **US7/AC6** **Given** đang ghi lên Redmine hoặc AI đang phân tích, **When** tôi bấm cập nhật, **Then** app không khởi động lại mà
   nói đợi việc đó xong.
7. **US7/AC7** **Given** app không tự cài được (không có bản ký cho máy này, mất mạng), **When** tôi xem phần Phiên bản, **Then**
   app nói rõ và đưa lệnh cài một dòng để chép.
8. **US7/AC8** **Given** nhắc đã bật và có biểu tượng thanh menu/khay, **When** tôi đóng cửa sổ, **Then** app chỉ ẩn và vẫn nhắc;
   mở lại từ biểu tượng (hoặc Dock trên macOS); **Thoát** mới tắt hẳn. Nhắc đã tắt thì đóng cửa sổ là thoát.
9. **US7/AC9** **Given** tôi bật **Mở cùng máy**, **When** đăng nhập lại vào máy, **Then** app chạy ẩn, không mở cửa sổ.
10. **US7/AC10** **Given** tôi đang dùng bản cũ, **When** tôi cập nhật bằng nút trong app cũ hoặc bằng lệnh cài, **Then** bản mới
    thay đúng app đó, mở được ngay, và lựa chọn Mở cùng máy vẫn có hiệu lực.
11. **US7/AC11** **Given** tôi chọn mục ghi hôm nay hoặc Khớp nhanh ở biểu tượng app, **When** hôm nay đã đủ giờ, **Then** app chỉ báo đã đủ; chưa đủ thì Khớp nhanh dùng tin Google Chat của hôm nay, không lấy được thì mở hộp chọn tin.

---

### Edge Cases

- **EC1** Tháng không có logtime, ngày không có báo cáo, danh sách lịch sử trống: mỗi nơi nói chỗ này chứa gì và cách thêm mục đầu tiên.
- **EC2** Redmine chậm, mất kết nối hoặc trả lỗi 5xx giữa lúc ghi: mục đó đánh dấu chưa chắc; thử lại tìm logtime hoặc task con đã có trước khi tạo, không tạo hai lần.
- **EC3** Hai lần bấm **Ghi ngay** liền nhau, hoặc Enter lúc đang ghi: chỉ một lô được tạo.
- **EC4** Đóng app hoặc thoát khi một lô đang ghi: app hỏi trước, và không cắt ngang giữa một mục.
- **EC5** Cài đặt hoặc file lịch sử bị hỏng, hoặc do bản app mới hơn tạo ra: app giữ nguyên file, báo rõ, không ghi đè.
- **EC6** Máy không có kho khoá của hệ điều hành dùng được: app lưu khoá theo cách dự phòng của bản cũ, với quyền chỉ chủ file đọc được.
- **EC7** AI chạy quá lâu, agent chưa cài hoặc chưa đăng nhập, người dùng huỷ giữa chừng: có câu nói việc làm tiếp, không ghi gì, và dừng được.
- **EC8** Gõ tiếng Việt bằng Telex hoặc VNI (Enter lúc đang ghép chữ không gửi đi), báo cáo rất dài, tên task có ký tự lạ.
- **EC9** Redmine dùng chứng chỉ SSL tự ký: tuỳ chọn chấp nhận vẫn có và vẫn áp dụng cho mọi lệnh gọi.
- **EC10** Cùng một lô được mở từ hai nơi (Lịch sử và hộp thoại ghi): hai nơi cho cùng một trạng thái, không bản nào ghi đè bản kia.
- **EC11** Mở app lần đầu sau khi cập nhật từ bản cũ: không mất lần phân tích gần nhất hay ghi nhớ task; macOS có thể hỏi lại quyền Keychain, từ chối thì app nói cách làm tiếp và không xoá key.
- **EC12** Cửa sổ thu về 800×500 trong lúc hộp thoại xác nhận ghi đang mở với danh sách dài: nút **Ghi ngay** và nút huỷ vẫn thấy.
- **EC13** Ubuntu không hiện được biểu tượng khay: app vẫn chạy, và đóng cửa sổ là thoát chứ không ẩn mất.
- **EC14** File cập nhật tải dở hoặc sai chữ ký: không cài gì, bản đang dùng vẫn chạy, có nút thử lại và lệnh cài.
- **EC15** Giờ trên Redmine thay đổi sau khi phân tích (log tay, log từ máy khác, hay kết quả còn lại từ lần mở trước): app đọc lại khi mở kết quả và trước hộp thoại xác nhận, tính lại giờ trống, bỏ việc đã log, giữ lựa chọn của người dùng và không tính hai lần phần chính nó vừa ghi. Số giờ sẽ ghi mà đổi thì app dừng lại để người dùng xem; không đọc được thì báo và không mở xác nhận.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Bản mới PHẢI làm được mọi việc của bản cũ trong story 1 tới 7; kịch bản của spec `001-quick-match-free-hours` vẫn có hiệu lực.
- **FR-002**: Bản mới PHẢI đọc và ghi cùng cài đặt, hồ sơ Redmine, khoá API, đăng nhập Google Chat, lịch sử ghi và ghi nhớ task như bản cũ, ở cùng chỗ, không cần chuyển đổi và không bắt nhập lại (US1/AC4, EC11).
- **FR-003**: App PHẢI chỉ ghi lên Redmine sau khi người dùng xác nhận trong hộp thoại hiện đủ những gì sẽ tạo hoặc đổi.
- **FR-004**: Logtime đã ghi PHẢI không bao giờ bị sửa hay xoá, app không có thao tác hoàn tác; chỉ tên task được đổi.
- **FR-005**: AI và Google Chat PHẢI chỉ đọc: không công cụ chạy lệnh, sửa file hay gửi tin nhắn nào được mở cho chúng.
- **FR-006**: Mỗi mục ghi PHẢI chống trùng: lỗi mạng hoặc bấm lặp không bao giờ tạo hai logtime hay hai task con cho cùng một mục.
- **FR-007**: App PHẢI kiểm tra trước khi ghi: giờ hợp lệ, có issue, task con đủ thông tin, tên mới không trống, mỗi ngày không quá 24 giờ kể cả giờ đã có trên Redmine.
- **FR-008**: Việc gọi mạng, đọc ghi đĩa và chạy agent PHẢI không làm cửa sổ đứng hình; trong lúc chờ luôn có trạng thái đang tải riêng, khác với trạng thái trống.
- **FR-009**: Mỗi trang PHẢI có đủ năm trạng thái: đang tải, trống, lỗi (có nút thử lại), có dữ liệu, và dùng được ở 800×500.
- **FR-010**: Câu báo cho người dùng PHẢI nói việc làm tiếp, không in đường dẫn hệ thống, mã lỗi thô, khoá hay token; chi tiết kỹ thuật chỉ vào log.
- **FR-011**: Khoá API, token và nội dung báo cáo PHẢI không vào repo, log hay câu báo lỗi.
- **FR-012**: Mọi lệnh PHẢI khai báo một lần; phím tắt, menu và bảng lệnh PHẢI đọc từ đó và hiện phím trên nút tương ứng.
- **FR-013**: Mọi việc chính PHẢI làm được chỉ bằng bàn phím, và Esc đóng hộp thoại rồi trả focus về chỗ để phím tắt chạy tiếp.
- **FR-014**: App PHẢI luôn tối, theo token màu và quy tắc của `DESIGN.md`: vàng chỉ cho việc chính, lựa chọn và liên kết; focus bàn phím là vòng trắng; màu trạng thái ngày luôn kèm số giờ hoặc chữ; chữ đạt tương phản tối thiểu 4,5:1.
- **FR-015**: Cửa sổ PHẢI mở ở 1280×800, không thu nhỏ hơn 800×500, và nhớ kích thước lần trước.
- **FR-016**: App PHẢI giữ biểu tượng thanh menu/khay, chạy nền và nhắc log giờ vào giờ đã đặt (mặc định 17:30) của ngày làm việc, mỗi ngày một lần, cùng lựa chọn mở cùng máy.
- **FR-017**: App PHẢI tự kiểm tra bản mới và cập nhật ngay trong app (tải, kiểm chữ ký, khởi động lại), có lệnh cài làm đường dự phòng. Người đang ở bản cũ PHẢI lên được bản mới bằng chính nút cập nhật đó.
- **FR-018**: Bản mới PHẢI chạy trên macOS 11+ (Intel và Apple Silicon) và Ubuntu 22.04+ (`amd64`), phát hành dưới cùng tên file cài như bản cũ.
- **FR-019**: Khi bản mới đạt đủ story 1 tới 7 trên cả hai hệ, dự án PHẢI bỏ giao diện cũ và lớp Tauri, không giữ hai bản song song; không phát hành bản mới thiếu một story.
- **FR-020**: Hỏi trước khi thoát hoặc chuyển trang nếu còn việc chưa lưu hoặc đang ghi; đang ghi cũng tính là chưa xong ở mọi đường thoát.

### Key Entities

- **Cài đặt**: địa chỉ Redmine, tuỳ chọn chứng chỉ, giờ mỗi ngày, ngày làm việc, ngày lễ, cấu hình nghỉ phép, việc lặp lại, agent AI, nhắc log giờ.
- **Lô ghi**: một lần ghi đã xác nhận; có các mục (logtime mới, task con mới, đổi tên task), mỗi mục có trạng thái (chờ, đã ghi, lỗi, chưa chắc).
- **Kết quả phân tích**: việc chia theo ngày từ một báo cáo; mỗi việc có task cha, task con, giờ và ô chọn.
- **Ghi nhớ task**: dòng báo cáo đã quen và task cha, task con của nó, dùng cho Khớp nhanh và gợi ý.
- **Lệnh**: một việc người dùng làm được, có tên, nhóm, phím tắt; nút, menu và bảng lệnh cùng dùng.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Người đã dùng bản cũ mở bản mới và thấy Lịch tháng của mình trong 3 giây, không nhập lại địa chỉ, key hay cài đặt nào.
- **SC-002**: Chỉ bằng bàn phím, từ Lịch tháng tới màn hình dán báo cáo trong tối đa 2 lần bấm phím.
- **SC-003**: Trong 100 lần ghi thử với lỗi mạng chèn ngẫu nhiên và bấm lặp, số logtime trùng bằng 0.
- **SC-004**: Mọi trang dùng được và mọi nút chính nằm trong khung ở 800×500.
- **SC-005**: Khi cửa sổ có việc đang chạy lâu (phân tích AI, ghi lô, tải lịch), cửa sổ vẫn nhận phím và chuột; người dùng chuyển trang được trong dưới 0,2 giây.
- **SC-006**: Với cùng báo cáo và cùng ghi nhớ task, Khớp nhanh của bản mới cho cùng kết quả giờ từng việc với bản cũ.
- **SC-007**: Mọi câu báo lỗi trong các kịch bản của spec này nói việc làm tiếp và không chứa đường dẫn hay khoá.

## Assumptions

- Người dùng yêu cầu dựng lại bằng GPUI theo bộ chuẩn `den-vang` và theo hệ thống của dự án Màu Phim: lõi thuần, lớp dịch vụ làm mọi việc nặng, và lớp giao diện. Yêu cầu này thay cho giao diện web hiện tại; spec chỉ nói người dùng thấy gì, cách chia crate nằm ở plan.
- Các crate hiện có (`redmine-client`, `logtime-core`, `logtime-engine`, `ai-bridge`, `google-chat`) là phần lõi, giữ hành vi; chỉ giao diện và lớp ghép bên trên được viết lại.
- Bố cục, màu và tên trang giữ như `DESIGN.md` và bản cũ: thanh điều hướng dọc, bốn trang việc hằng ngày, Cài đặt ở cuối, thanh trạng thái.
- Giao diện tiếng Việt như bản cũ; chưa làm giao diện tiếng Anh.
- Người dùng đã chọn giữ ngang bản cũ: đủ biểu tượng khay và nhắc nền, tự cập nhật trong app, cả macOS và Ubuntu.
- Plan phải xác minh công cụ giao diện mới đáp ứng được macOS 11 và Ubuntu 22.04; macOS 11 và máy Ubuntu thật được kiểm trước khi phát hành (quyết định 2026-12-29, chấp nhận rủi ro phát hiện muộn); không đạt thì sửa FR-018 với sự đồng ý của người dùng.
- Bản nháp đang gõ chỉ sống trong lúc app chạy, ở cả bản cũ lẫn bản mới. Group Google Chat đã nhớ nằm trong bộ nhớ của khung web cũ: bản mới có thể phải chọn lại group một lần, sau đó nhớ như cũ.
- **Chưa làm ở bản này**: giao diện sáng, tự đổi phím tắt, thêm tính năng mới ngoài những gì bản cũ đã có. Ngoại lệ là những thứ bộ chuẩn `den-vang` yêu cầu mà bản cũ chưa có: menu, phím tắt, bảng lệnh, cỡ cửa sổ 1280×800 (tối thiểu 800×500, bản cũ là 1180×780 và 960×620).
- Cần Redmine local trong `docker/` để thử thao tác ghi, theo `docs/development.md`; seed không phủ đủ luồng nghỉ phép theo tháng, nên story 4 cần dựng thêm cấu trúc nghỉ trên Redmine local.

## Checks *(mandatory)*

- **Data and permissions**: Chỉ ghi lên Redmine qua lô đã xác nhận (FR-003); không sửa, xoá hay hoàn tác logtime đã ghi (FR-004, US3/AC5); AI và Google Chat chỉ đọc (FR-005). Ghi file cài đặt và lịch sử tuần tự, qua file tạm rồi đổi tên; file hỏng hoặc mới hơn không bị ghi đè (EC5). Lỗi giữa chừng để mục lỗi nằm lại trong lô, không mất mục đã ghi (US2/AC5, EC2).
- **States**: Đang tải khác trống; lỗi đọc có nút thử lại; lỗi ghi giữ lại chữ đã gõ; nút khoá khi đang ghi; việc nguy hiểm hỏi trước và Esc huỷ; ở 800×500 mọi nút chính còn thấy (FR-009, US6/AC3, EC12).
- **Compatibility**: Cài đặt, `redmine-profile.md`, khoá API trong kho khoá của máy (hoặc file dự phòng), `logtime.db` với lô ghi, ghi nhớ task và lần phân tích gần nhất của bản cũ mở được ngay, không cần chuyển đổi (US1/AC4, FR-002, EC11). Nút cập nhật và lệnh cài của bản cũ đưa được người dùng lên bản mới (US7/AC10).

<!--
  Every acceptance scenario keeps its id (US1/AC1) and every edge case too (EC1), in bold at the start of its list item.
  Give new ones the next free number, and never reuse or renumber an id: scripts/tdd check looks for a test of each.
-->
