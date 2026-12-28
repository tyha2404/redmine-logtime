import type { FixedEntry, ReportView } from "./api";

/**
 * Recurring work on the workdays without a report. The user may have been off,
 * so it starts unticked: only they can say it took place.
 */
export function recurringOnMissing(view: Pick<ReportView, "recurring" | "missing">): FixedEntry[] {
  return (view.recurring ?? []).filter((f) => view.missing?.includes(f.date));
}
