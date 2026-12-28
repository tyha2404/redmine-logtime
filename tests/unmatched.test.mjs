import assert from "node:assert/strict";
import { test } from "node:test";
import { leftOutNotes } from "../src/unmatched.ts";

const on = (day, ...texts) => texts.map((text) => ({ date: `2026-10-${day}`, text }));

test("the note names the unknown lines of its day", () => {
  const unmatched = [...on(27, "a", "b", "c", "d", "e", "f", "g"), ...on(28, "Viết tài liệu API")];
  assert.deepEqual(leftOutNotes({ unmatched }, "2026-10-28"), ["Còn 1 việc chưa nhận ra: “Viết tài liệu API”."]);
  assert.deepEqual(leftOutNotes({ unmatched }, "2026-10-27"), [
    "Còn 7 việc chưa nhận ra: “a”, “b”, “c”, “d”, “e” và 2 dòng khác.",
  ]);
  assert.deepEqual(leftOutNotes({ unmatched }, "2026-10-29"), []);
  assert.deepEqual(leftOutNotes({ unmatched: unmatched.slice(0, 5) }, "2026-10-27"), [
    "Còn 5 việc chưa nhận ra: “a”, “b”, “c”, “d”, “e”.",
  ]);
  // Reports saved by older versions.
  assert.deepEqual(leftOutNotes({}, "2026-10-28"), []);
});

test("the note points to the leave form", () => {
  const unwritten_leave = on(28, "nghỉ buổi sáng");
  assert.deepEqual(leftOutNotes({ unmatched: on(28, "a"), unwritten_leave }, "2026-10-28"), [
    "Còn 1 việc chưa nhận ra: “a”.",
    "Báo cáo có nghỉ phép, chưa ghi. Dùng Xin nghỉ trên Lịch tháng.",
  ]);
  assert.deepEqual(leftOutNotes({ unwritten_leave }, "2026-10-27"), []);
});
