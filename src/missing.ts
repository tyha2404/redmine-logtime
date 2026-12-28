import type { FixedEntry, ReportView } from "./api";

type Analysis = Pick<ReportView["analysis"], "tasks" | "unmatched" | "unwritten_leave">;

/**
 * Recurring work on the workdays without a report, or whose report tells of
 * leave and no work. The user may have been off all day, so it starts
 * unticked: only they can say it took place.
 */
export function recurringOnMissing(
  view: Pick<ReportView, "recurring" | "missing"> & { analysis?: Analysis },
): FixedEntry[] {
  return (view.recurring ?? []).filter((f) => view.missing?.includes(f.date) || onlyLeave(view.analysis, f.date));
}

function onlyLeave(analysis: Analysis | undefined, date: string): boolean {
  if (!analysis?.unwritten_leave?.some((l) => l.date === date)) return false;
  const worked = analysis.tasks.some((t) => t.days.some((d) => d.date === date));
  return !worked && !analysis.unmatched?.some((u) => u.date === date);
}
