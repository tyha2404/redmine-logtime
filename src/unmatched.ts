import type { ReportView } from "./api";

const SHOWN = 5;

/** What a quick match left out of `date`, for the day's card. */
export function leftOutNotes(
  analysis: Pick<ReportView["analysis"], "unmatched" | "unwritten_leave">,
  date: string,
): string[] {
  const notes: string[] = [];
  const lines = (analysis.unmatched ?? []).filter((u) => u.date === date);
  const shown = lines
    .slice(0, SHOWN)
    .map((u) => `“${u.text}”`)
    .join(", ");
  const more = lines.length > SHOWN ? ` và ${lines.length - SHOWN} dòng khác` : "";
  if (lines.length > 0) notes.push(`Còn ${lines.length} việc chưa nhận ra: ${shown}${more}.`);
  if (analysis.unwritten_leave?.some((l) => l.date === date))
    notes.push("Báo cáo có nghỉ phép, chưa ghi. Dùng Xin nghỉ trên Lịch tháng.");
  return notes;
}
