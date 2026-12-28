# Quickstart: kiểm tra tính năng

Cần: `npm ci`, Rust stable, Google Chrome.

```sh
scripts/tdd gate          # mọi suite, gồm @e2e
make mock                 # xem tay tại http://localhost:1430/?page=calendar
```

Trong bản mock, chọn 29/10, bấm “Nhập báo cáo ngày này”, dán từng báo cáo rồi bấm Khớp nhanh. Tên việc đã nhớ nằm trong
`src/mock.ts`.

| Báo cáo | Kết quả mong đợi |
|---|---|
| 2 việc đã nhớ, 2 việc mới, bỏ việc lặp lại | 2h mỗi việc đã nhớ, 4h / 8h, không xanh, “Còn 2 việc chưa nhận ra” |
| 1 việc đã nhớ, “nghỉ buổi sáng” | 4h hoặc ít hơn cho việc đó, ghi chú nghỉ phép |
| Chỉ việc đã nhớ | 8h / 8h, xanh, không ghi chú |

Xem thêm ở cửa sổ 960×620, giao diện sáng và tối: ghi chú xuống dòng, không bị cắt.

Dữ liệu: [data-model.md](./data-model.md). Hình dạng trả về: [contracts/report-view.md](./contracts/report-view.md).
