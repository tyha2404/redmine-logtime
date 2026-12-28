import assert from "node:assert/strict";
import { test } from "node:test";
import { recurringOnMissing } from "../src/missing.ts";

const entry = (id, date) => ({ id, date, issue_id: 9, label: "#9", hours: 0.5, activity_id: null, comments: "" });

test("recurring work on days without a report starts unticked", () => {
  const recurring = [entry("daily", "2026-10-27"), entry("daily", "2026-10-28"), entry("weekly", "2026-10-28")];
  const got = recurringOnMissing({ recurring, missing: ["2026-10-28"] });
  assert.deepEqual(got, [recurring[1], recurring[2]]);
});

test("reports saved by older versions keep every tick", () => {
  assert.deepEqual(recurringOnMissing({ recurring: [entry("daily", "2026-10-28")] }), []);
  assert.deepEqual(recurringOnMissing({ missing: ["2026-10-28"] }), []);
});

test("recurring work on a day of leave only starts unticked", () => {
  const on = (date) => ({ date, text: "nghỉ" });
  const work = { days: [{ date: "2026-10-28", weight: 1 }] };
  const recurring = ["2026-10-26", "2026-10-27", "2026-10-28"].map((d) => entry("daily", d));
  const analysis = {
    tasks: [work],
    unmatched: [on("2026-10-27")],
    unwritten_leave: [on("2026-10-26"), on("2026-10-27"), on("2026-10-28")],
  };
  assert.deepEqual(recurringOnMissing({ recurring, missing: [], analysis }), [recurring[0]]);
  // Work already logged leaves a day without tasks, but it is no leave.
  const other = [entry("daily", "2026-10-29")];
  assert.deepEqual(recurringOnMissing({ recurring: other, missing: [], analysis }), []);
});
