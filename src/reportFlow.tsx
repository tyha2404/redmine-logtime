import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  api,
  errorText,
  issueBrief,
  newId,
  type Activity,
  type Batch,
  type DayPlan,
  type FixedEntry,
  type IssueBrief,
  type LearnedTask,
  type PlanItem,
  type Profile,
  type ReportView,
  type Settings,
  type SubtaskDraft,
  type TaskView,
  type WritePlan,
} from "./api";
import { fmtDayLong, fmtDayShort, fmtHours } from "./fmt";
import { giveFocus } from "./focus";
import IssuePicker from "./IssuePicker";
import { Icon } from "./icons";
import { buildLeave, type ParentCache } from "./leave";
import { recurringOnMissing } from "./missing";
import { leftOutNotes } from "./unmatched";
import QuotaRail from "./QuotaRail";
import { recurringId, recurringItem, subjectOf } from "./recurring";
import { useToast } from "./toast";
import { useAiRun } from "./useAiRun";
import { SubtaskFieldInputs, useSubtaskFields, type PickedFields } from "./SubtaskFields";
import { useDraft } from "./useDraft";
import WriteDialog from "./WriteDialog";
import { failedOps, replacedBy } from "./writePhase";

const EPS = 1e-6;
/** `parent_reason` of a task settled from the remembered choices (ai-bridge memory.rs). */
const REMEMBERED = "Lần trước bạn đã chọn task này.";

/** What the user decided for one task of the report. */
export interface Choice {
  parent: IssueBrief | null;
  /** "new" creates a sub-task named `subject`; a number logs on that existing sub-task. */
  subtask: "new" | number;
  subject: string;
  /** Idempotency key of the new sub-task, renewed when its parent or name changes. */
  subKey: string;
  /** Time-entry activity picked by the AI or the user; null falls back to the default. */
  activity: number | null;
}

export interface DayHours {
  id: string;
  date: string;
  hours: number;
  /** Ticked to be written. */
  on: boolean;
  /** Already on Redmine from an earlier write of this report. */
  written: boolean;
}

/** Parents the user logged on lately, shared by every parent picker for a few minutes. */
let recent: { at: number; list: Promise<IssueBrief[]> } | null = null;
function recentParents(): Promise<IssueBrief[]> {
  if (!recent || Date.now() - recent.at > 5 * 60_000) {
    const list = api.recentParents().then((l) => l.map(issueBrief));
    list.catch(() => (recent = null));
    recent = { at: Date.now(), list };
  }
  return recent.list;
}

const itemId = (task: string, date: string) => `${task}|${date}`;
const leaveId = (date: string) => `leave|${date}`;

/** A report and everything the user decided about it, kept while the app runs (see `useDraft`). */
interface ReportDraft {
  text: string;
  /** The last report saved for this slot has been read into the draft. */
  restored: boolean;
  view: ReportView | null;
  tasks: TaskView[];
  choices: Record<string, Choice>;
  plans: DayPlan[];
  /** Hours the user typed, by item id; the planner's split otherwise. */
  edits: Record<string, number>;
  /** Hours written to Redmine from this analysis, by item id. */
  written: Record<string, number>;
  /** Entries Redmine refused, by item id: writing them again replaces these ops. */
  refused: Record<string, number>;
  /** Unticked entries (task and date, or a day off), by item id. */
  off: Set<string>;
  /** Custom field values picked for new sub-tasks. */
  picked: PickedFields;
}

/** A new analysis, before the user changes anything. */
const analysed = (v: ReportView | null): Omit<ReportDraft, "text"> => ({
  restored: true,
  view: v,
  tasks: v?.tasks ?? [],
  choices: Object.fromEntries(
    (v?.tasks ?? []).map((t) => [
      t.task.key,
      {
        parent: t.parent,
        subtask: t.existing_subtask?.id ?? "new",
        subject: t.task.subtask_subject || t.task.text,
        subKey: newId(),
        activity: t.task.activity_id ?? null,
      },
    ]),
  ),
  plans: [],
  edits: {},
  written: {},
  refused: {},
  off: new Set(v ? recurringOnMissing(v).map(recurringId) : []),
  picked: {},
});

const NO_REPORT: ReportDraft = { text: "", ...analysed(null), restored: false };

/**
 * Report text → Claude analysis → per-task choices (parent, sub-task, hours)
 * → one confirmed write to Redmine. Shared by the "Ghi logtime" page (one or
 * many days, `day` = null) and the calendar's day panel (`day` = that date).
 */
export function useReportFlow(day: string | null, settings: Settings) {
  const slot = day ? `day:${day}` : "report";
  const ai = useAiRun(slot);
  // Written to even when an analysis ends after the user left the page.
  const [draft, patch] = useDraft(slot, NO_REPORT);
  const { text, restored, view, tasks, choices, plans, edits, written, refused, off } = draft;
  const [profile, setProfile] = useState<Profile | null>(null);
  /** Activities a work entry can use (leave ones left out), for the activity picker. */
  const [activities, setActivities] = useState<Activity[]>([]);
  const [notice, setNotice] = useState<string | null>(null);
  /** The user's sub-tasks under each parent, to log on one that exists. */
  const [children, setChildren] = useState<Record<number, IssueBrief[]>>({});
  const asked = useRef(new Set<number>());

  const setText = (text: string) => patch({ text });
  const adopt = useCallback((v: ReportView | null) => patch(analysed(v)), [patch]);

  // The first time since the app started: what was last analysed for this slot.
  useEffect(() => {
    if (restored) return;
    api
      .getLastReport(day)
      .then((r) => patch((d) => (d.restored || d.text ? { restored: true } : { text: r.text, ...analysed(r.view) })))
      .catch(() => patch({ restored: true }));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [day, patch]);
  useEffect(() => {
    let live = true;
    api.getProfile().then((p) => live && setProfile(p));
    return () => {
      live = false;
    };
  }, []);

  /** Recurring work as it will be written: ticked ones, with the hours the user typed. */
  const fixed = useMemo(
    () =>
      (view?.recurring ?? [])
        .filter((f) => !off.has(recurringId(f)))
        .map((f) => ({ ...f, hours: edits[recurringId(f)] ?? f.hours })),
    [view, off, edits],
  );
  const fixedKey = JSON.stringify(fixed);

  // The planner splits each day among the ticked entries only, after the
  // recurring work that comes off the free hours first.
  const planView = useMemo(
    () =>
      view && {
        ...view,
        recurring: JSON.parse(fixedKey) as FixedEntry[],
        analysis: {
          ...view.analysis,
          tasks: view.analysis.tasks.map((t) => ({
            ...t,
            days: t.days.filter((d) => !off.has(itemId(t.key, d.date))),
          })),
        },
      },
    [view, off, fixedKey],
  );

  // Re-split the hours whenever the selection changes. Until the new split
  // arrives the old one is stale, so writing waits for it.
  const [planning, setPlanning] = useState(false);
  useEffect(() => {
    if (!planView) return;
    let live = true;
    setPlanning(true);
    api
      .planReport(planView, [])
      .then((p) => live && patch({ plans: p }))
      .catch((e) => live && setNotice(errorText(e)))
      .finally(() => live && setPlanning(false));
    return () => {
      live = false;
    };
  }, [planView, patch]);

  // Sub-tasks of every chosen parent, fetched once each.
  useEffect(() => {
    for (const c of Object.values(choices)) {
      const id = c.parent?.id;
      if (!id || asked.current.has(id)) continue;
      asked.current.add(id);
      api
        .listChildren(id)
        .then((list) => setChildren((m) => ({ ...m, [id]: list.map(issueBrief) })))
        .catch(() => asked.current.delete(id));
    }
  }, [choices]);

  const analyze = async () => {
    setNotice(null);
    const v = await ai.run(() => api.analyzeReport(text, day));
    if (v) adopt(v);
  };

  /** Matches the report (or `src`, just set as the text) against tasks written before, without Claude. */
  const quick = async (src: string = text) => {
    setNotice(null);
    const v = await ai.run(() => api.quickReport(src, day), "Đang khớp với việc đã ghi trước đây");
    if (v) adopt(v);
  };

  useEffect(() => {
    const leave = new Set(settings.leave_types.flatMap((t) => (t.activity_id ? [t.activity_id] : [])));
    api
      .listActivities()
      .then((all) =>
        setActivities(all.filter((a) => a.active && (!leave.has(a.id) || a.id === settings.default_activity_id))),
      )
      .catch(() => {});
  }, [settings.leave_types, settings.default_activity_id]);

  const setChoice = (key: string, change: Partial<Choice>) =>
    patch((d) => ({ choices: { ...d.choices, [key]: { ...d.choices[key], ...change } } }));

  const setOn = (ids: string[], on: boolean) =>
    patch((d) => {
      const off = new Set(d.off);
      ids.forEach((id) => (on ? off.delete(id) : off.add(id)));
      return { off };
    });

  /**
   * Unticks every pending entry of tasks that still have no parent. The hours
   * of the other ticked entries are pinned first, so they stay as planned and
   * the freed hours are left for a later analysis (Redmine's own hours are
   * taken off then).
   */
  const dropParentless = () => {
    const parentless = (t: TaskView) => !choices[t.task.key]?.parent;
    const drop = tasks.filter(parentless).flatMap((t) => daysOf(t).filter((d) => d.on && !d.written));
    if (!drop.length) return;
    const pin: Record<string, number> = {};
    for (const t of tasks.filter((x) => !parentless(x)))
      for (const d of daysOf(t)) if (d.on && !d.written) pin[d.id] = d.hours;
    patch((d) => ({ edits: { ...d.edits, ...pin } }));
    setOn(
      drop.map((d) => d.id),
      false,
    );
  };

  const changeParent = (key: string, parent: IssueBrief) => {
    setChoice(key, { parent, subtask: "new", subKey: newId() });
    patch((d) => ({
      tasks: d.tasks.map((t) =>
        t.task.key === key ? { ...t, problems: t.problems.filter((p) => !p.includes("task cha")) } : t,
      ),
    }));
  };

  const changeSubject = (key: string, subject: string) => setChoice(key, { subject, subKey: newId() });

  const setHours = (id: string, hours: number) => patch((d) => ({ edits: { ...d.edits, [id]: hours } }));

  /** Options for "Task con": the user's sub-tasks of the parent, plus the one Claude found. */
  const subtasksOf = (t: TaskView): IssueBrief[] => {
    const c = choices[t.task.key];
    const list = (c?.parent && children[c.parent.id]) || [];
    const found = t.existing_subtask;
    return found && found.parent_id === c?.parent?.id && !list.some((x) => x.id === found.id) ? [found, ...list] : list;
  };

  /** Parents in this report (chosen, or found by Claude), listed first in every parent picker. */
  const reportParents = useMemo(() => {
    const all = [...Object.values(choices).map((c) => c.parent), ...tasks.map((t) => t.parent)];
    return all.filter((p, i): p is IssueBrief => !!p && all.findIndex((x) => x?.id === p.id) === i);
  }, [choices, tasks]);

  const planned = useMemo(() => new Set(view?.days.map((d) => d.date)), [view]);
  const allocations = plans.flatMap((p) => p.allocations);

  /** Hours of a task per reported day: what the user typed, else the planner's split. */
  const daysOf = (t: TaskView): DayHours[] =>
    t.task.days
      .filter((d) => planned.has(d.date))
      .map((d) => {
        const id = itemId(t.task.key, d.date);
        const split = allocations.find((a) => a.task === t.task.key && a.date === d.date)?.hours ?? 0;
        const on = !off.has(id);
        return { id, date: d.date, hours: written[id] ?? (on ? (edits[id] ?? split) : 0), on, written: id in written };
      });

  /** Work still to write: ticked entries with hours, minus what is on Redmine already. */
  const pending = tasks.flatMap((t) =>
    daysOf(t)
      .filter((d) => d.on && !d.written && d.hours > EPS)
      .map((d) => ({ t, d })),
  );
  const leave = (view?.analysis.leave ?? []).filter((l) => planned.has(l.date));
  const leaveOn = (date: string) => !off.has(leaveId(date));
  const pendingLeave = leave.filter((l) => leaveOn(l.date) && !(leaveId(l.date) in written));
  /** Recurring work of each reported day, with its tick and hours (like `daysOf`). */
  const recurring = (view?.recurring ?? [])
    .filter((f) => planned.has(f.date))
    .map((f) => {
      const id = recurringId(f);
      const on = !off.has(id);
      return { f, id, on, written: id in written, hours: written[id] ?? (on ? (edits[id] ?? f.hours) : 0) };
    });
  const pendingRecurring = recurring.filter((r) => r.on && !r.written && r.hours > EPS);
  /** Every entry that can be ticked, for "Chọn tất cả". */
  const allIds = [
    ...tasks.flatMap((t) =>
      daysOf(t)
        .filter((d) => !d.written)
        .map((d) => d.id),
    ),
    ...leave.filter((l) => !(leaveId(l.date) in written)).map((l) => leaveId(l.date)),
    ...recurring.filter((r) => !r.written).map((r) => r.id),
  ];
  const totalHours =
    pending.reduce((s, x) => s + x.d.hours, 0) +
    pendingLeave.reduce((s, l) => s + l.hours, 0) +
    pendingRecurring.reduce((s, r) => s + r.hours, 0);
  const count = pending.length + pendingLeave.length + pendingRecurring.length;

  const trackerId = settings.subtask_tracker_id ?? profile?.subtask_tracker_id ?? null;
  const tasksToWrite = [...new Set(pending.map((x) => x.t))];
  /** Tasks with entries still ticked but no parent. */
  const parentlessCount = tasksToWrite.filter((t) => !choices[t.task.key].parent).length;
  const missingParent = tasksToWrite.filter((t) => !choices[t.task.key].parent).length;
  const needsTracker = tasksToWrite.some((t) => choices[t.task.key].subtask === "new");
  // Custom fields Redmine requires on the new sub-tasks (e.g. Epic Type), chosen
  // on each row. Keyed by task: a new sub-task's own key changes with its name.
  const fields = useSubtaskFields(
    tasks.flatMap((t) => {
      const c = choices[t.task.key];
      if (!trackerId || !c?.parent || c.subtask !== "new" || !daysOf(t).some((d) => !d.written)) return [];
      const subtask: SubtaskDraft = {
        key: t.task.key,
        parent_id: c.parent.id,
        parent_subject: "",
        project_id: c.parent.project_id,
        project_name: "",
        tracker_id: trackerId,
        subject: "",
      };
      return [{ subtask, error: null }];
    }),
    [draft.picked, (picked) => patch((d) => ({ picked: picked(d.picked) }))],
  );
  const blankField = tasksToWrite
    .filter((t) => choices[t.task.key].subtask === "new")
    .flatMap((t) => fields.values[t.task.key] ?? [])
    .find((v) => !v.value.length);
  const badHours = pending.some((x) => !(x.d.hours <= 24)) || pendingRecurring.some((r) => !(r.hours <= 24));
  const blankSubject = tasksToWrite.some(
    (t) => choices[t.task.key].subtask === "new" && !choices[t.task.key].subject.trim(),
  );
  const duplicateCount = tasks.filter((t) => t.task.days.length === 0 && t.duplicates.length > 0).length;
  /** A day cannot hold more than 24h: Redmine's hours, what was written here, and what is ticked. */
  const overfullDay = [...planned].sort().find((date) => {
    const before = view?.days.find((d) => d.date === date)?.existing_hours ?? 0;
    const work = tasks
      .flatMap((t) => daysOf(t))
      .filter((d) => d.date === date && (d.on || d.written))
      .reduce((s, d) => s + d.hours, 0);
    const l = leave.find((x) => x.date === date);
    const off = l && (leaveOn(date) || leaveId(date) in written) ? l.hours : 0;
    const rec = recurring.filter((r) => r.f.date === date && (r.on || r.written)).reduce((s, r) => s + r.hours, 0);
    return before + work + off + rec > 24 + EPS;
  });
  const blocker =
    missingParent > 0
      ? `${missingParent} việc chưa có task cha.`
      : blankSubject
        ? "Nhập tên cho task con mới."
        : needsTracker && !trackerId
          ? "Chưa chọn tracker cho task con trong Cài đặt."
          : blankField
            ? `Chọn ${blankField.name} cho task con mới.`
            : badHours
              ? "Số giờ mỗi ngày phải từ 0 đến 24."
              : overfullDay
                ? `Ngày ${fmtDayShort(overfullDay)} vượt 24h, hãy giảm số giờ.`
                : pendingLeave.length > 0 && settings.leave_types.length === 0
                  ? "Báo cáo có ngày nghỉ nhưng chưa cài nghỉ phép trong Cài đặt (mục Nghỉ phép, “Tìm trên Redmine”)."
                  : count === 0
                    ? "Không có giờ nào để ghi."
                    : null;

  /** The entries and new sub-tasks to send, for the confirmation dialog. */
  const buildPlan = async (): Promise<WritePlan | null> => {
    if (!view || blocker || planning) return null;
    setNotice(null);
    const items: PlanItem[] = [];
    const subtasks: SubtaskDraft[] = [];
    for (const t of tasksToWrite) {
      const c = choices[t.task.key];
      const parent = c.parent!;
      let target: PlanItem["target"];
      if (c.subtask === "new") {
        subtasks.push({
          key: c.subKey,
          parent_id: parent.id,
          parent_subject: parent.subject,
          project_id: parent.project_id,
          project_name: parent.project_name,
          tracker_id: trackerId!,
          subject: c.subject.trim(),
          custom_fields: fields.values[t.task.key],
        });
        target = { type: "new_subtask", key: c.subKey };
      } else {
        const sub = subtasksOf(t).find((x) => x.id === c.subtask);
        target = { type: "issue", issue_id: c.subtask, label: `#${c.subtask}${sub ? ` ${sub.subject}` : ""}` };
      }
      for (const { d } of pending.filter((x) => x.t === t)) {
        items.push({
          id: d.id,
          date: d.date,
          target,
          hours: d.hours,
          activity_id: c.activity ?? settings.default_activity_id,
          comments: t.task.comment || t.task.text,
          kind: "work",
        });
      }
    }
    for (const r of pendingRecurring) items.push(recurringItem(r.f, settings, r.hours));
    // Each day off becomes its own issue under HR's parent for that month.
    try {
      const cache: ParentCache = new Map();
      for (const l of pendingLeave) {
        const type = settings.leave_types.find((x) => x.key === l.kind) ?? settings.leave_types[0];
        const span = l.hours + EPS >= settings.hours_per_day ? "full" : "half";
        const built = await buildLeave({ settings, type, date: l.date, span, cache });
        items.push({ ...built.item, id: leaveId(l.date), hours: l.hours });
        subtasks.push(built.subtask);
      }
    } catch (e) {
      setNotice(errorText(e));
      return null;
    }
    return { items, subtasks, replaces: replacedBy(items, refused) };
  };

  /**
   * Records what a write put on Redmine. The saved analysis is dropped so a
   * restart cannot write it twice; once nothing is left, the result closes.
   * Returns how many entries were written.
   */
  const afterWrite = async (batch: Batch): Promise<number> => {
    // A refusal tells which fields the remaining rows have to ask for.
    if (batch.ops.some((o) => o.payload.op === "create_subtask" && o.status === "failed")) fields.reload();
    patch((d) => ({ refused: { ...d.refused, ...failedOps(batch) } }));
    const done = batch.ops.filter((o) => o.payload.op === "create_time_entry" && o.status === "done");
    if (done.length === 0) return 0;
    const now = { ...written };
    for (const o of done) if (o.payload.op === "create_time_entry") now[o.payload.id] = o.payload.hours;
    patch({ written: now });
    // Remember each written task's parent and sub-task for the next report.
    const learned: LearnedTask[] = [];
    for (const t of tasks) {
      const c = choices[t.task.key];
      if (!c?.parent || !daysOf(t).some((d) => d.id in now && !(d.id in written))) continue;
      const created = batch.ops.find(
        (o) => o.payload.op === "create_subtask" && o.payload.key === c.subKey && o.status === "done",
      );
      const sub = c.subtask === "new" ? null : subtasksOf(t).find((x) => x.id === c.subtask);
      learned.push({
        text: t.task.text,
        parent_id: c.parent.id,
        parent_subject: c.parent.subject,
        subtask_id: c.subtask === "new" ? (created?.result_id ?? null) : c.subtask,
        subtask_subject: sub?.subject ?? c.subject.trim(),
        project_hint: t.task.project_hint,
        comment: t.task.comment,
      });
    }
    if (learned.length) await api.rememberTasks(learned).catch(() => {});
    await api.clearLastReport(day).catch(() => {});
    const left =
      pending.some((x) => !(x.d.id in now)) ||
      pendingLeave.some((l) => !(leaveId(l.date) in now)) ||
      pendingRecurring.some((r) => !(r.id in now));
    if (!left) adopt(null);
    return done.length;
  };

  /** Drops the analysis; the text stays for reference. */
  const finish = async () => {
    adopt(null);
    await api.clearLastReport(day).catch(() => {});
  };

  return {
    ai,
    text,
    setText,
    restored,
    view,
    tasks,
    choices,
    activities,
    defaultActivityId: settings.default_activity_id,
    setChoice,
    setOn,
    dropParentless,
    parentlessCount,
    allIds,
    off,
    leaveOn,
    leaveId,
    changeParent,
    changeSubject,
    setHours,
    subtasksOf,
    reportParents,
    daysOf,
    plans,
    planning,
    written,
    profile,
    notice,
    analyze,
    quick,
    duplicateCount,
    leave,
    recurring,
    totalHours,
    count,
    blocker,
    fields,
    buildPlan,
    afterWrite,
    finish,
  };
}

export type ReportFlow = ReturnType<typeof useReportFlow>;

/** One-line summary of an analysed report. */
export function summaryLine(f: ReportFlow): string {
  const v = f.view!;
  const scope = v.day
    ? ""
    : v.analysis.period_from === v.analysis.period_to
      ? `Báo cáo ngày ${fmtDayShort(v.analysis.period_from)}: `
      : `Báo cáo từ ${fmtDayShort(v.analysis.period_from)} đến ${fmtDayShort(v.analysis.period_to)}: `;
  const parts = [
    f.count > 0 ? `${scope}${f.count} logtime, ${fmtHours(f.totalHours)} sẽ được ghi` : `${scope}chưa chọn gì để ghi`,
  ];
  if (f.leave.length) parts.push(`${f.leave.length} ngày nghỉ phép`);
  if (f.duplicateCount) parts.push(`${f.duplicateCount} việc trùng đã bỏ qua`);
  let s = parts.join(", ") + ".";
  if (v.skipped_future.length) s += ` Bỏ qua ${v.skipped_future.map(fmtDayShort).join(", ")} vì chưa tới.`;
  return s.charAt(0).toUpperCase() + s.slice(1);
}

/**
 * The analysed report grouped by day: tick entries, fix hours, and change a
 * task's parent and sub-task (for all its days); then write to Redmine after
 * a confirmation dialog.
 */
export function ReportResult({
  f,
  settings,
  compact = false,
  onWritten,
  onOpenHistory,
}: {
  f: ReportFlow;
  settings: Settings;
  compact?: boolean;
  onWritten?: () => void;
  onOpenHistory?: () => void;
}) {
  const toast = useToast();
  const [plan, setPlan] = useState<WritePlan | null>(null);
  const [preparing, setPreparing] = useState(false);
  /** The entry whose task is being changed, shown under that entry. */
  const [editing, setEditing] = useState<string | null>(null);
  const view = f.view!;
  const allOn = f.allIds.every((id) => !f.off.has(id));
  const skipped = f.tasks.filter((t) => t.task.days.length === 0);
  const missing = view.missing ?? [];
  const days = view.days.filter(
    (d) =>
      d.workday ||
      d.existing_hours > 0 ||
      f.leave.some((l) => l.date === d.date) ||
      f.tasks.some((t) => t.task.days.some((x) => x.date === d.date)),
  );

  const open = async () => {
    setPreparing(true);
    try {
      setPlan(await f.buildPlan());
    } finally {
      setPreparing(false);
    }
  };

  const closed = async (batch: Batch | null) => {
    setPlan(null);
    if (!batch) return;
    const n = await f.afterWrite(batch);
    const failed = batch.ops.filter((o) => o.payload.op === "create_time_entry" && o.status === "failed").length;
    if (n > 0) {
      onWritten?.();
      toast(
        failed ? `Đã ghi ${n} logtime lên Redmine, ${failed} mục lỗi chưa ghi.` : `Đã ghi ${n} logtime lên Redmine.`,
        { tone: failed ? "error" : "ok" },
      );
      // The write button is off when nothing is left to write.
      requestAnimationFrame(() => giveFocus([box.current]));
    }
  };

  const box = useRef<HTMLDivElement>(null);

  return (
    <div ref={box} tabIndex={-1} className={`composer-result${compact ? " is-compact" : ""}`}>
      <p className="composer-sum">{summaryLine(f)}</p>

      {missing.length > 0 && (
        <div className="missing-alert" role="alert">
          <Icon name="warning" size={16} />
          <div>
            <p>
              Không có báo cáo cho {missing.map(fmtDayShort).join(", ")}. App không tự điền việc từ kế hoạch tuần vào{" "}
              {missing.length > 1 ? "các ngày" : "ngày"} này.
            </p>
            <p>Nếu anh/chị nghỉ, dùng Xin nghỉ trên Lịch tháng. Nếu có làm, thêm báo cáo ngày rồi phân tích lại.</p>
          </div>
        </div>
      )}

      {view.analysis.questions.length > 0 && (
        <div className="ai-questions">
          <p>Cần anh/chị kiểm tra (sửa báo cáo rồi chạy lại nếu cần):</p>
          <ul>
            {view.analysis.questions.map((q) => (
              <li key={q}>{q}</li>
            ))}
          </ul>
        </div>
      )}

      <div className="rtasks-head">
        <h3 className="composer-sub">{days.length > 1 ? `Theo ngày (${days.length} ngày)` : "Việc trong báo cáo"}</h3>
        <div className="rtasks-actions">
          {f.parentlessCount > 0 && (
            <button
              className="link"
              onClick={() => {
                f.dropParentless();
                // This button goes away with them.
                box.current?.focus({ preventScroll: true });
              }}
              disabled={f.ai.running || f.planning}
              title="Giữ nguyên giờ của các việc còn lại; chạy lại phân tích sau khi có task cha để bù phần giờ thiếu."
            >
              Bỏ chọn {f.parentlessCount} việc chưa có task cha
            </button>
          )}
          {f.allIds.length > 1 && (
            <button className="link" onClick={() => f.setOn(f.allIds, !allOn)} disabled={f.ai.running}>
              {allOn ? "Bỏ chọn tất cả" : "Chọn tất cả"}
            </button>
          )}
        </div>
      </div>

      <div className="rdays">
        {days.map((day) => (
          <DayGroup key={day.date} f={f} day={day} settings={settings} editing={editing} onEdit={setEditing} />
        ))}
      </div>

      {skipped.length > 0 && (
        <section className="rskipped">
          <h3 className="composer-sub">Đã log trước đó, không ghi lại</h3>
          <ul>
            {skipped.map((t) => (
              <li key={t.task.key}>
                <strong>{t.task.text}</strong>
                {t.duplicates.map((d) => (
                  <span key={d.date} className="muted">
                    {" "}
                    · {fmtDayShort(d.date)}: {d.reason}
                  </span>
                ))}
              </li>
            ))}
          </ul>
        </section>
      )}

      <div className="composer-actions">
        {(f.blocker || f.notice) && <p className="notice error">{f.notice ?? f.blocker}</p>}
        <button
          className="btn primary"
          disabled={!!f.blocker || f.ai.running || f.planning || preparing}
          onClick={open}
        >
          {preparing
            ? "Đang chuẩn bị…"
            : f.planning
              ? "Đang chia giờ…"
              : `Ghi ${f.count} logtime (${fmtHours(f.totalHours)}) lên Redmine`}
        </button>
      </div>

      {plan && (
        <WriteDialog plan={plan} redmineUrl={settings.redmine_url} onClose={closed} onOpenHistory={onOpenHistory} />
      )}
    </div>
  );
}

/** One reported day: its total against the quota, then each entry to write. */
function DayGroup({
  f,
  day,
  settings,
  editing,
  onEdit,
}: {
  f: ReportFlow;
  day: ReportView["days"][number];
  settings: Settings;
  editing: string | null;
  onEdit: (id: string | null) => void;
}) {
  const hpd = settings.hours_per_day;
  const rows = f.tasks.flatMap((t) =>
    f
      .daysOf(t)
      .filter((d) => d.date === day.date)
      .map((d) => ({ t, d })),
  );
  const leave = f.leave.find((l) => l.date === day.date);
  const leaveWritten = !!leave && f.leaveId(day.date) in f.written;
  const leaveOn = !!leave && f.leaveOn(day.date);
  const fixed = f.recurring.filter((r) => r.f.date === day.date);
  const writtenHours =
    rows.filter((r) => r.d.written).reduce((s, r) => s + r.d.hours, 0) +
    (leaveWritten ? leave!.hours : 0) +
    fixed.filter((r) => r.written).reduce((s, r) => s + r.hours, 0);
  const plannedHours =
    rows.filter((r) => r.d.on && !r.d.written).reduce((s, r) => s + r.d.hours, 0) +
    (leave && leaveOn && !leaveWritten ? leave.hours : 0) +
    fixed.filter((r) => r.on && !r.written).reduce((s, r) => s + r.hours, 0);
  const existing = day.existing_hours + writtenHours;
  const total = existing + plannedHours;
  const state = total > hpd + EPS ? "over" : total + EPS >= hpd ? "full" : day.workday ? "short" : "off";
  const warnings: string[] = [];
  if (!day.workday && plannedHours > EPS) warnings.push("Ngày nghỉ hoặc ngày lễ.");
  if (f.view?.missing?.includes(day.date)) warnings.push("Không có báo cáo, có thể là ngày nghỉ.");
  if (total > hpd + EPS) warnings.push(`Vượt ${fmtHours(total - hpd)} so với ${fmtHours(hpd)}.`);
  else if (day.workday && total + EPS < hpd)
    warnings.push(`Còn thiếu ${fmtHours(hpd - total)} để đủ ${fmtHours(hpd)}.`);
  if (f.view) warnings.push(...leftOutNotes(f.view.analysis, day.date));
  const dups = f.tasks
    .filter((t) => t.task.days.length > 0)
    .flatMap((t) => t.duplicates.filter((d) => d.date === day.date).map((d) => ({ t, d })));
  const leaveType = leave && (settings.leave_types.find((x) => x.key === leave.kind) ?? settings.leave_types[0]);

  return (
    <section className="rday-group" aria-label={fmtDayLong(day.date)}>
      <header className="rday-head">
        <h4 className="rday-title">{fmtDayLong(day.date)}</h4>
        <span className={`rday-total is-${state}`}>
          {fmtHours(total)} / {fmtHours(hpd)}
        </span>
        <QuotaRail existing={existing} planned={plannedHours} quota={hpd} />
      </header>
      <ul className="rentries">
        {day.existing_hours > 0 && (
          <li className="rentry is-static">
            <span />
            <span className="rentry-text muted">Đã log trước đó trên Redmine</span>
            <span className="rentry-hours muted">{fmtHours(day.existing_hours)}</span>
          </li>
        )}
        {leave && (
          <li
            className={`rentry is-leave${leaveOn || leaveWritten ? "" : " is-off"}${leaveWritten ? " is-written" : ""}`}
          >
            <input
              type="checkbox"
              checked={leaveOn || leaveWritten}
              disabled={leaveWritten || f.ai.running}
              onChange={(e) => f.setOn([f.leaveId(day.date)], e.target.checked)}
              aria-label={`Ghi nghỉ phép ngày ${fmtDayShort(day.date)}`}
            />
            <span className="rentry-text">{leaveType?.label ?? "Nghỉ phép"}</span>
            <span className="rentry-hours">{leaveWritten ? `✓ ${fmtHours(leave.hours)}` : fmtHours(leave.hours)}</span>
          </li>
        )}
        {fixed.map((r) => (
          <li
            key={r.id}
            className={`rentry is-recurring${r.on || r.written ? "" : " is-off"}${r.written ? " is-written" : ""}`}
          >
            <input
              type="checkbox"
              checked={r.on || r.written}
              disabled={r.written || f.ai.running}
              onChange={(e) => f.setOn([r.id], e.target.checked)}
              aria-label={`Ghi “${subjectOf(r.f.label)}” ngày ${fmtDayShort(day.date)}`}
            />
            <div className="rentry-main">
              <div className="rentry-text">
                {r.f.comments.trim() || subjectOf(r.f.label)}
                <span className="rentry-span">Lặp lại</span>
              </div>
              <span className="rentry-target is-static">
                <span className="rentry-id">#{r.f.issue_id}</span>
                <span className="rentry-name">{subjectOf(r.f.label)}</span>
              </span>
            </div>
            {r.written ? (
              <span className="rentry-hours is-done">✓ {fmtHours(r.hours)}</span>
            ) : (
              <HoursInput
                hours={r.hours}
                disabled={!r.on || f.ai.running}
                label={`Số giờ “${subjectOf(r.f.label)}” ngày ${fmtDayShort(day.date)}`}
                onChange={(h) => f.setHours(r.id, h)}
              />
            )}
          </li>
        ))}
        {rows.map(({ t, d }) => (
          <EntryRow
            key={d.id}
            f={f}
            view={t}
            day={d}
            editing={editing === d.id}
            onEdit={(on) => onEdit(on ? d.id : null)}
          />
        ))}
      </ul>
      {(warnings.length > 0 || dups.length > 0) && (
        <div className="rday-notes">
          {warnings.map((w) => (
            <p key={w} className="rwarn-line">
              {w}
            </p>
          ))}
          {dups.map(({ t, d }) => (
            <p key={t.task.key} className="muted small">
              Bỏ qua “{t.task.text}”: {d.reason}
            </p>
          ))}
        </div>
      )}
    </section>
  );
}

/** One task on one day: tick, hours, and where it is logged (shared by all its days). */
function EntryRow({
  f,
  view,
  day,
  editing,
  onEdit,
}: {
  f: ReportFlow;
  view: TaskView;
  day: DayHours;
  editing: boolean;
  onEdit: (on: boolean) => void;
}) {
  const target = useRef<HTMLButtonElement>(null);
  const c = f.choices[view.task.key];
  if (!c) return null;
  const t = view.task;
  const span = f.daysOf(view).length;
  const sub = c.subtask === "new" ? null : f.subtasksOf(view).find((x) => x.id === c.subtask);
  const conf = Math.round(t.parent_confidence * 100);
  const fromAi = !!c.parent && t.parent_issue_id === c.parent.id;
  const confClass = conf >= 80 ? "hi" : conf >= 60 ? "mid" : "lo";
  const label = fmtDayShort(day.date);
  const activity = f.activities.find((a) => a.id === (c.activity ?? f.defaultActivityId));

  return (
    <li
      className={`rentry${day.on || day.written ? "" : " is-off"}${day.written ? " is-written" : ""}${view.problems.length ? " is-unsure" : ""}`}
    >
      <input
        type="checkbox"
        checked={day.on || day.written}
        disabled={day.written || f.ai.running}
        onChange={(e) => f.setOn([day.id], e.target.checked)}
        aria-label={`Ghi “${t.text}” ngày ${label}`}
      />
      <div className="rentry-main">
        <div className="rentry-text">
          {t.text}
          {span > 1 && <span className="rentry-span">{span} ngày</span>}
        </div>
        <button
          ref={target}
          type="button"
          className={`rentry-target${c.parent ? "" : " is-missing"}`}
          onClick={() => onEdit(!editing)}
          disabled={day.written || f.ai.running}
          aria-expanded={editing}
          aria-label={`Đổi task cho “${t.text}”`}
        >
          {c.parent ? (
            <>
              <span className="rentry-id">#{c.parent.id}</span>
              <span className="rentry-name">{c.parent.subject}</span>
            </>
          ) : (
            <span>Chưa có task cha, bấm để chọn</span>
          )}
          <span className="rentry-arrow" aria-hidden>
            ›
          </span>
          {c.subtask === "new" ? (
            <span className="rentry-name">
              <span className="rentry-new">Mới</span> {c.subject || "chưa đặt tên"}
            </span>
          ) : (
            <span className="rentry-name">
              <span className="rentry-id">#{c.subtask}</span> {sub?.subject ?? ""}
            </span>
          )}
          {activity && <span className="rentry-activity">{activity.name}</span>}
          {fromAi &&
            (t.parent_reason === REMEMBERED ? (
              <span className="conf conf-hi" title={t.parent_reason}>
                Đã nhớ
              </span>
            ) : (
              <span className={`conf conf-${confClass}`}>{conf}%</span>
            ))}
        </button>
        {c.parent && c.subtask === "new" && !day.written && (
          <SubtaskFieldInputs subtaskKey={t.key} state={f.fields} disabled={!day.on || f.ai.running} />
        )}
        {view.problems.length > 0 && <p className="rentry-problem">{view.problems.join(" ")}</p>}
      </div>
      {day.written ? (
        <span className="rentry-hours is-done">✓ {fmtHours(day.hours)}</span>
      ) : (
        <HoursInput
          hours={day.hours}
          disabled={!day.on || f.ai.running}
          label={`Số giờ “${t.text}” ngày ${label}`}
          onChange={(h) => f.setHours(day.id, h)}
        />
      )}
      {editing && (
        <div className="rentry-editor">
          <TaskEditor f={f} view={view} span={span} />
          <button
            className="btn small"
            onClick={() => {
              onEdit(false);
              target.current?.focus();
            }}
          >
            Xong
          </button>
        </div>
      )}
    </li>
  );
}

/** Parent and sub-task of a task; the change applies to every day of it. */
function TaskEditor({ f, view, span }: { f: ReportFlow; view: TaskView; span: number }) {
  const c = f.choices[view.task.key];
  const t = view.task;
  const key = t.key;
  const fromAi = !!c.parent && t.parent_issue_id === c.parent.id;
  const defaultActivity = f.activities.find((a) => a.id === f.defaultActivityId);
  return (
    <>
      {span > 1 && (
        <p className="rentry-note">
          Áp dụng cho “{t.text}” ở cả {span} ngày.
        </p>
      )}
      <dl className="rtask-grid">
        <dt>Task cha</dt>
        <dd>
          <IssuePicker
            value={c.parent}
            onPick={(p) => f.changeParent(key, p)}
            label={`Task cha của “${t.text}”`}
            options={f.reportParents}
            load={recentParents}
            remote
            parentsOnly
          />
          {t.parent_reason && fromAi && <p className="rtask-reason">{t.parent_reason}</p>}
        </dd>
        <dt>Task con</dt>
        <dd>
          <div className="rtask-sub">
            <IssuePicker
              value={c.subtask === "new" ? null : (f.subtasksOf(view).find((x) => x.id === c.subtask) ?? null)}
              onPick={(sub) => f.setChoice(key, { subtask: sub.id })}
              label={`Task con của “${t.text}”`}
              options={f.subtasksOf(view)}
              extra={{
                label: "Tạo task con mới",
                chosen: c.subtask === "new",
                onPick: () => f.setChoice(key, { subtask: "new" }),
              }}
              disabled={!c.parent}
              empty="Chọn task cha trước"
            />
            {c.subtask === "new" && (
              <input
                className="subject-input"
                value={c.subject}
                onChange={(e) => f.changeSubject(key, e.target.value)}
                placeholder="Tên task con mới"
                aria-label={`Tên task con mới cho “${t.text}”`}
              />
            )}
          </div>
        </dd>
        <dt>Hoạt động</dt>
        <dd>
          <select
            className="activity-select"
            value={c.activity ?? ""}
            onChange={(e) => f.setChoice(key, { activity: e.target.value ? Number(e.target.value) : null })}
            aria-label={`Hoạt động của “${t.text}”`}
          >
            <option value="">{defaultActivity ? `Mặc định (${defaultActivity.name})` : "Mặc định của Redmine"}</option>
            {f.activities.map((a) => (
              <option key={a.id} value={a.id}>
                {a.name}
              </option>
            ))}
          </select>
        </dd>
      </dl>
    </>
  );
}

/** Hours of one entry; 0 leaves it out. */
function HoursInput({
  hours,
  disabled,
  label,
  onChange,
}: {
  hours: number;
  disabled: boolean;
  label: string;
  onChange: (h: number) => void;
}) {
  const [raw, setRaw] = useState(String(hours));
  useEffect(() => setRaw(String(hours)), [hours]);
  const commit = () => {
    const h = Number(raw.replace(",", "."));
    if (Number.isFinite(h) && h >= 0) onChange(Math.round(h * 4) / 4);
    else setRaw(String(hours));
  };
  return (
    <label className={`rentry-hours hinput${hours <= EPS ? " is-zero" : ""}`}>
      <input
        type="text"
        inputMode="decimal"
        value={disabled && hours <= EPS ? "" : raw}
        disabled={disabled}
        onChange={(e) => setRaw(e.target.value)}
        onBlur={commit}
        onKeyDown={(e) => e.key === "Enter" && (e.target as HTMLInputElement).blur()}
        aria-label={label}
      />
      <span>h</span>
    </label>
  );
}
