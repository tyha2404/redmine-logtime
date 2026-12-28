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
