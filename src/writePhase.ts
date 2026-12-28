import type { Batch, Op, PlanItem } from "./api";

/** Where the write dialog is: asking, sending, or showing what Redmine answered. */
export type Phase =
  | { kind: "confirm" }
  | { kind: "running"; what: "write"; ops: Op[] }
  | { kind: "running"; what: "retry"; ops: Op[]; batch: Batch }
  | { kind: "done"; batch: Batch };

/**
 * A write or retry was refused as a whole (e.g. no connection): back to the
 * step it came from, so the dialog can be closed or tried again. A retry that
 * stopped midway keeps what it did write.
 */
export function afterRejected(phase: Phase): Phase {
  if (phase.kind !== "running") return phase;
  return phase.what === "write" ? { kind: "confirm" } : { kind: "done", batch: { ...phase.batch, ops: phase.ops } };
}

/** The time entries Redmine refused: op id by plan item id. */
export function failedOps(batch: Batch): Record<string, number> {
  return Object.fromEntries(
    batch.ops.flatMap((o) =>
      o.payload.op === "create_time_entry" && o.status === "failed" ? [[o.payload.id, o.id]] : [],
    ),
  );
}

/** The refused ops that writing `items` replaces. */
export function replacedBy(items: PlanItem[], failed: Record<string, number>): number[] {
  return items.flatMap((i) => (i.id in failed ? [failed[i.id]] : []));
}
