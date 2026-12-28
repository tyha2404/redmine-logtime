import assert from "node:assert/strict";
import { test } from "node:test";
import { afterRejected, failedOps, replacedBy } from "../src/writePhase.ts";

const op = (id, item, status, op = "create_time_entry") => ({ id, seq: id, status, payload: { op, id: item } });
const batch = (...ops) => ({ id: 1, created_at: "", label: "", redmine_url: "", ops });

test("a retry that cannot start goes back to the result, with its buttons", () => {
  const b = batch(op(1, "a", "done"), op(2, "b", "failed"));
  assert.deepEqual(afterRejected({ kind: "running", what: "retry", ops: b.ops, batch: b }), { kind: "done", batch: b });
});

test("a retry that stops midway keeps what was written", () => {
  const b = batch(op(1, "a", "failed"), op(2, "b", "failed"));
  const ops = [op(1, "a", "done"), b.ops[1]];
  const got = afterRejected({ kind: "running", what: "retry", ops, batch: b });
  assert.equal(got.kind, "done");
  assert.deepEqual(got.batch.ops, ops);
});

test("a write that is refused goes back to the confirmation", () => {
  assert.deepEqual(afterRejected({ kind: "running", what: "write", ops: [] }), { kind: "confirm" });
});

test("entries written again name the failed ops they replace", () => {
  const failed = failedOps(
    batch(op(1, "k1", "failed", "create_subtask"), op(2, "a", "done"), op(3, "b", "failed"), op(4, "c", "failed")),
  );
  assert.deepEqual(failed, { b: 3, c: 4 });
  assert.deepEqual(replacedBy([{ id: "a" }, { id: "b" }, { id: "new" }], failed), [3]);
});
