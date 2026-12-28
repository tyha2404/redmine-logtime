import assert from "node:assert/strict";
import { beforeEach, test } from "node:test";
import { clearDraft, clearDrafts, onDraftChange, patchDraft, readDraft } from "../src/drafts.ts";

const EMPTY = { text: "", hours: {} };
const read = (slot) => readDraft(slot, EMPTY);
const patch = (slot, p) => patchDraft(slot, EMPTY, p);

beforeEach(clearDrafts);

test("a draft is still there after its page was left", () => {
  const leave = onDraftChange(() => {});
  patch("report", { text: "Sửa feedback" });
  patch("report", (d) => ({ hours: { ...d.hours, a: 2 } }));
  leave();
  assert.deepEqual(read("report"), { text: "Sửa feedback", hours: { a: 2 } });
  // An analysis may also end while no page is showing it.
  patch("report", { hours: { a: 3 } });
  assert.deepEqual(read("report"), { text: "Sửa feedback", hours: { a: 3 } });
});

test("each day keeps its own draft", () => {
  patch("day:2026-10-28", { text: "một" });
  patch("day:2026-10-29", { text: "hai" });
  clearDraft("day:2026-10-29");
  assert.equal(read("day:2026-10-28").text, "một");
  assert.equal(read("day:2026-10-29"), EMPTY);
});

test("the page showing a draft hears of every change", () => {
  let heard = 0;
  const stop = onDraftChange(() => heard++);
  patch("report", { text: "a" });
  // React compares snapshots: reading twice gives the same object.
  assert.equal(read("report"), read("report"));
  clearDraft("report");
  assert.equal(heard, 2);
  stop();
  patch("report", { text: "b" });
  assert.equal(heard, 2);
});
