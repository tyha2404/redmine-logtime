# Contract: `quick_report`, `get_last_report`, `plan_report`

Chỉ thêm trường; tham số và tên lệnh không đổi. `src/api.ts` và `src/mock.ts` theo cùng hình dạng.

```jsonc
{
  "analysis": {
    // …
    "unmatched": [{ "date": "2026-10-28", "text": "Viết tài liệu API" }],
    "unwritten_leave": [{ "date": "2026-10-28", "text": "nghỉ buổi sáng" }]
  },
  "days": [
    { "date": "2026-10-28", "workday": true, "existing_hours": 0, "leave_hours": 0, "capacity": 8, "reserved": 6 }
  ]
}
```

- Thiếu trường (kết quả lưu từ bản cũ): đọc như rỗng và 0. Trong `src/api.ts` ba trường là tuỳ chọn.
- `plan_report` đọc `days[].reserved`; tổng `allocations` của một ngày không vượt `capacity − reserved − việc lặp lại`.
- `analyze_report` trả `unmatched` và `unwritten_leave` rỗng, `reserved` bằng 0.

## Ghi chú trên thẻ ngày

| Điều kiện | Nội dung |
|---|---|
| `u ≥ 1` | `Còn {u} việc chưa nhận ra: “a”, “b”.` Tối đa 5 dòng, sau đó ` và {n} dòng khác` |
| ngày có dòng trong `unwritten_leave` | `Báo cáo có nghỉ phép, chưa ghi. Dùng Xin nghỉ trên Lịch tháng.` |
