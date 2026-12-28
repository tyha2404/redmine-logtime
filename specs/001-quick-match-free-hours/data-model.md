# Data Model

## `Unmatched` (mới, `ai-bridge::report`)

| Trường | Kiểu | Ý nghĩa |
|---|---|---|
| `date` | ngày | Ngày của dòng báo cáo |
| `text` | chuỗi | Nội dung dòng, đã bỏ ký hiệu đầu dòng |

Dòng trùng ghi chú của một logtime đã có trong ngày thì bị bỏ, cùng phần của nó trong câu hỏi (EC11).

Trong một ngày, hai dòng giống nhau (không phân biệt hoa thường, dấu câu) chỉ có một phần tử (EC4).

## `ReportAnalysis` (thêm)

| Trường | Kiểu | Mặc định | Ý nghĩa |
|---|---|---|---|
| `unmatched` | danh sách `Unmatched` | rỗng | Việc chưa nhận ra có ngày rõ ràng (EC3) |
| `unwritten_leave` | danh sách `Unmatched` | rỗng | Dòng nghỉ phép của chính ngày đó (EC9) mà Khớp nhanh không ghi |

Chỉ Khớp nhanh điền hai trường này. Phân tích bằng AI luôn để rỗng, kể cả khi agent tự trả về chúng (FR-009).
`build_view` bỏ khỏi `unwritten_leave` dòng của những ngày đã có nghỉ phép trên Redmine, cùng câu nhắc của ngày đó trong `questions`
(US2/AC3).

## `DayCapacity` (thêm)

| Trường | Kiểu | Mặc định | Ý nghĩa |
|---|---|---|---|
| `reserved` | số giờ | 0 | Giờ phải để trống, bội số của 0.5 trừ khi giờ trống không chẵn |

Quy tắc, với `C` là `capacity`, `H` là số giờ một ngày, `F` là giờ việc lặp lại, `k` là số việc đã nhớ, `u` là số việc chưa
nhận ra của ngày:

1. `L = min(H / 2, C)` nếu ngày có dòng trong `unwritten_leave`, ngược lại 0.
2. `R = max(C − L − F, 0)`.
3. `U = min(R, R × u / (k + u) làm tròn lên 0.5)`, bằng 0 khi `u = 0`.
4. `reserved = L + U`. Luôn có `0 ≤ reserved ≤ C`.

`plan` chia `max(C − reserved − F, 0)`. `reserved` không đổi khi người dùng chọn hay bỏ chọn việc.
