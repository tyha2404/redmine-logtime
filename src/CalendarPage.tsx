import { useCallback, useEffect, useMemo, useRef, useState, type CSSProperties } from "react";
import AddEntryForm, { addSlot } from "./AddEntryForm";
import AiLog from "./AiLog";
import GchatImport, { appendBlocks, dayChatBlocks } from "./GchatImport";
import { CalendarSkeleton, PanelSkeleton, Skel } from "./Skeleton";
import LeaveForm, { leaveSlot } from "./LeaveForm";
import {
  api,
  errorText,
  type Batch,
  type DayStatus,
  type DaySummary,
  type MonthSummary,
  type Settings,
  type WritePlan,
} from "./api";
import { batchWhat, fmtDayLong, fmtDayShort, fmtHours, isMainOp, isoOf, parseIso, todayIso } from "./fmt";
import { Icon } from "./icons";
import PageHeader, { RefreshButton } from "./PageHeader";
import QuotaRail from "./QuotaRail";
import { recurringDue, recurringItem, subjectOf } from "./recurring";
import RecurringFill, { monthRecurring } from "./RecurringFill";
import RenameTask from "./RenameTask";
import { ReportResult, useReportFlow } from "./reportFlow";
import { fmtDays } from "./leave";
import { useToast } from "./toast";
import { exitDelay } from "./useModal";
import WriteDialog from "./WriteDialog";
import { clearDraft } from "./drafts";
import { giveFocus } from "./focus";
import { useRunFocus } from "./useRunFocus";
import { useDraft } from "./useDraft";
import { failedOps } from "./writePhase";

const WEEKDAYS = ["T2", "T3", "T4", "T5", "T6", "T7", "CN"];

export const STATUS_LABEL: Record<DayStatus, string> = {
  full: "Đủ giờ",
  partial: "Thiếu giờ",
  missing: "Chưa log",
  over: "Vượt giờ",
  leave: "Nghỉ phép",
  weekend: "Ngày nghỉ",
  holiday: "Ngày lễ",
  future: "Chưa tới",
};

const LEGEND: DayStatus[] = ["full", "partial", "missing", "over", "leave"];

/** A request from the tray: open today's panel, or quick-match today's Google Chat messages. */
export type DayAsk = { panel: "report" | "quick"; n: number };

interface Props {
  settings: Settings;
  onOpenSettings: () => void;
  onOpenHistory: () => void;
  /** Opens the report page (one or several days). */
  onOpenReport: () => void;
  onOpenLeave: () => void;
  /** Report the short workdays (up to today) of the month shown in one go. */
  onFillMissing: (dates: string[]) => void;
  ask: DayAsk | null;
  /** The panel has acted on `ask`. */
  onAskTaken: () => void;
}

export default function CalendarPage({
  settings,
  onOpenSettings,
  onOpenHistory,
  onOpenReport,
  onOpenLeave,
  onFillMissing,
  ask,
  onAskTaken,
}: Props) {
  const now = new Date();
  const [ym, setYm] = useState({
    year: now.getFullYear(),
    month: now.getMonth() + 1,
  });
  const [summary, setSummary] = useState<MonthSummary | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [selected, setSelected] = useState<string>(todayIso());
  /** "Ghi việc lặp lại": picking the month's entries, then writing them. */
  const [fillingRecurring, setFillingRecurring] = useState(false);
  const [recurringPlan, setRecurringPlan] = useState<WritePlan | null>(null);
  const toast = useToast();
  const hpd = settings.hours_per_day;

  const load = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      setSummary(await api.monthSummary(ym.year, ym.month));
    } catch (e) {
      setSummary(null);
      setError(errorText(e));
    } finally {
      setLoading(false);
    }
  }, [ym]);

  useEffect(() => {
    load();
  }, [load]);

  const shift = (delta: number) => {
    setYm(({ year, month }) => {
      const d = new Date(year, month - 1 + delta, 1);
      return { year: d.getFullYear(), month: d.getMonth() + 1 };
    });
  };

  const goToday = () => {
    setYm({ year: now.getFullYear(), month: now.getMonth() + 1 });
    setSelected(todayIso());
  };

  // A tray request jumps to today; today's panel acts on it, then it is cleared.
  useEffect(() => {
    if (ask) goToday();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [ask?.n]);
  const openAsk = ask && selected === todayIso() ? ask : null;

  // Arrow keys move the selection like a desktop calendar; crossing the
  // month edge flips the month.
  const onGridKey = (e: React.KeyboardEvent) => {
    const step = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -7, ArrowDown: 7 }[e.key];
    if (!step) return;
    e.preventDefault();
    const d = parseIso(selected);
    d.setDate(d.getDate() + step);
    const next = isoOf(d);
    setSelected(next);
    if (d.getMonth() + 1 !== ym.month || d.getFullYear() !== ym.year) {
      setYm({ year: d.getFullYear(), month: d.getMonth() + 1 });
    }
    requestAnimationFrame(() => document.querySelector<HTMLElement>(`[data-date="${next}"]`)?.focus());
  };

  // Monday-first grid: blank cells before the 1st, then the month in weeks.
  const leading = useMemo(() => (new Date(ym.year, ym.month - 1, 1).getDay() + 6) % 7, [ym]);
  /** The loaded month, once it is the one on screen (not the previous one). */
  const shown = summary && summary.year === ym.year && summary.month === ym.month ? summary : null;
  const weeks = useMemo(() => {
    if (!summary) return [];
    const cells: (DaySummary | null)[] = [...Array(leading).fill(null), ...summary.days];
    while (cells.length % 7) cells.push(null);
    return Array.from({ length: cells.length / 7 }, (_, i) => cells.slice(i * 7, i * 7 + 7));
  }, [summary, leading]);
  const selectedDay = summary?.days.find((d) => d.date === selected) ?? null;
  /** Rows the month needs, known before its data arrives (keeps the skeleton the same size). */
  const weekCount = Math.ceil((leading + new Date(ym.year, ym.month, 0).getDate()) / 7);
  const today = todayIso();
  /** Workdays up to today still short of hours in the month shown. */
  const shortDays = (shown?.days ?? [])
    .filter((d) => (d.status === "missing" || d.status === "partial") && d.date <= today)
    .map((d) => d.date);
  const isCurrentMonth = ym.year === now.getFullYear() && ym.month === now.getMonth() + 1;
  /** Recurring work still due on the month's workdays up to today. */
  const recurringLeft = monthRecurring(settings, shown, today);

  return (
    <div className="calendar-page">
      <PageHeader
        title="Lịch tháng"
        description="Giờ đã log trên Redmine theo từng ngày."
        actions={
          <>
            <div className="nav-group" role="group" aria-label="Chọn tháng">
              <button
                className="nav-btn icon-only"
                onClick={() => shift(-1)}
                aria-label="Tháng trước"
                title="Tháng trước"
              >
                <Icon name="chevronLeft" />
              </button>
              <MonthPicker ym={ym} onPick={(y, m) => setYm({ year: y, month: m })} />
              <button className="nav-btn icon-only" onClick={() => shift(1)} aria-label="Tháng sau" title="Tháng sau">
                <Icon name="chevronRight" />
              </button>
            </div>
            <button className="nav-btn nav-solo" onClick={goToday} disabled={isCurrentMonth && selected === today}>
              Hôm nay
            </button>
            <RefreshButton loading={loading} onClick={load} />
          </>
        }
      />
      <section className="calendar-col">
        <header className="month-head">
          <MonthStats s={shown} hpd={hpd} onJumpMissing={(d) => setSelected(d)} onOpenLeave={onOpenLeave} />
        </header>

        {error ? (
          <div className="empty">
            <p>{error}</p>
            <button className="btn primary" onClick={onOpenSettings}>
              Mở cài đặt
            </button>
          </div>
        ) : (
          <>
            {!shown ? (
              <CalendarSkeleton weeks={weekCount} />
            ) : (
              <div
                className="grid"
                role="grid"
                aria-busy={loading}
                onKeyDown={onGridKey}
                style={{ "--weeks": weeks.length } as CSSProperties}
              >
                {WEEKDAYS.map((w) => (
                  <div key={w} className="grid-head" role="columnheader">
                    {w}
                  </div>
                ))}
                <div className="grid-head week-head" role="columnheader">
                  Tuần
                </div>
                {weeks.map((week, wi) => (
                  <WeekRow
                    key={wi}
                    week={week}
                    hoursPerDay={hpd}
                    today={today}
                    selected={selected}
                    onSelect={setSelected}
                  />
                ))}
              </div>
            )}

            {/* The legend row always stands, so the grid stays put whether or not there is a fill action. */}
            <div className="calendar-foot">
              <ul className="legend">
                {LEGEND.map((s) => (
                  <li key={s}>
                    <span className={`swatch s-${s}`} aria-hidden />
                    {STATUS_LABEL[s]}
                  </li>
                ))}
              </ul>
              <div className="calendar-actions">
                {recurringLeft.length > 0 && (
                  <button
                    className="btn small"
                    onClick={() => setFillingRecurring(true)}
                    title="Ghi việc lặp lại cho các ngày làm việc tới hôm nay còn thiếu, chọn bỏ từng ngày trước khi ghi"
                  >
                    <Icon name="recurring" size={14} />
                    Ghi {recurringLeft.length} việc lặp lại
                  </button>
                )}
                {shortDays.length > 0 && (
                  <button
                    className="btn small"
                    onClick={() => onFillMissing(shortDays)}
                    title="Lấy tin Google Chat của các ngày thiếu giờ rồi khớp nhanh, để duyệt và ghi một lần"
                  >
                    <Icon name="report" size={14} />
                    Điền {shortDays.length} ngày thiếu
                  </button>
                )}
              </div>
            </div>
          </>
        )}
      </section>

      {fillingRecurring && (
        <RecurringFill
          entries={recurringLeft}
          settings={settings}
          month={ym.month}
          onClose={() => setFillingRecurring(false)}
          onConfirm={(plan) => {
            setFillingRecurring(false);
            setRecurringPlan(plan);
          }}
        />
      )}
      {recurringPlan && (
        <WriteDialog
          plan={recurringPlan}
          redmineUrl={settings.redmine_url}
          onOpenHistory={onOpenHistory}
          onClose={(batch) => {
            setRecurringPlan(null);
            const ok =
              batch?.ops.filter((o) => o.payload.op === "create_time_entry" && o.status === "done").length ?? 0;
            if (ok === 0) return;
            load();
            toast(`Đã ghi ${ok} logtime việc lặp lại lên Redmine.`);
          }}
        />
      )}

      {!shown && !error ? (
        <PanelSkeleton />
      ) : (
        <DayPanel
          key={selected}
          day={selectedDay}
          settings={settings}
          onOpenSettings={onOpenSettings}
          onOpenHistory={onOpenHistory}
          onWritten={load}
          ask={openAsk}
          onAskTaken={onAskTaken}
        />
      )}
    </div>
  );
}

function WeekRow(props: {
  week: (DaySummary | null)[];
  hoursPerDay: number;
  today: string;
  selected: string;
  onSelect: (date: string) => void;
}) {
  const { week, hoursPerDay, today, selected, onSelect } = props;
  const days = week.filter((d): d is DaySummary => !!d);
  const logged = days.reduce((s, d) => s + d.hours, 0);
  // Quota for this week's workdays inside the month; days off and holidays don't count.
  const expected = days.filter((d) => d.status !== "weekend" && d.status !== "holiday").length * hoursPerDay;
  const short = days.some((d) => d.status === "missing" || d.status === "partial");
  const tone = short ? "is-short" : expected > 0 && logged >= expected ? "is-full" : "";

  return (
    <>
      {week.map((day, i) =>
        day ? (
          <DayCell
            key={day.date}
            day={day}
            hoursPerDay={hoursPerDay}
            isToday={day.date === today}
            isSelected={day.date === selected}
            onSelect={() => onSelect(day.date)}
          />
        ) : (
          <div key={`b${i}`} aria-hidden />
        ),
      )}
      <div
        className={`week-sum ${tone}`}
        role="gridcell"
        aria-label={`Tuần: ${fmtHours(logged)} trên ${fmtHours(expected)}`}
      >
        {expected > 0 && (
          <>
            <span className="week-logged">{fmtHours(logged)}</span>
            <span className="week-expected">/ {fmtHours(expected)}</span>
            <span className="week-bar" aria-hidden>
              <span style={{ width: `${Math.min(logged / expected, 1) * 100}%` }} />
            </span>
          </>
        )}
      </div>
    </>
  );
}

/**
 * The month at a glance, in the toolbar: logged against expected with a
 * bar, what is missing so far (jumps to the first such day), days off
 * (opens the leave page) and the workdays still to come.
 */
function MonthStats(props: {
  s: MonthSummary | null;
  hpd: number;
  onJumpMissing: (date: string) => void;
  onOpenLeave: () => void;
}) {
  const { s, hpd, onJumpMissing, onOpenLeave } = props;
  if (!s) {
    return (
      <div className="month-stats" aria-busy="true">
        <Skel w="auto" h={60} r={0} />
        <Skel w="auto" h={60} r={0} />
        <Skel w="auto" h={60} r={0} />
        <Skel w="auto" h={60} r={0} />
      </div>
    );
  }
  const pct = s.expected_hours > 0 ? Math.min(s.total_hours / s.expected_hours, 1) : 0;
  const firstMissing = s.days.find((d) => d.status === "missing" || d.status === "partial");
  const leaveHours = s.days.reduce((n, d) => n + d.leave_hours, 0);
  const ahead = s.days.filter((d) => d.status === "future").length;
  return (
    <div className="month-stats">
      <div className="stat stat-progress" title={`${Math.round(pct * 100)}% định mức của tháng`}>
        <span className="stat-label">Đã log</span>
        <span className="stat-value">
          <strong>{fmtHours(s.total_hours)}</strong> / {fmtHours(s.expected_hours)}
        </span>
        <span className="stat-bar" aria-hidden>
          <span style={{ width: `${pct * 100}%` }} />
        </span>
      </div>
      {s.missing_days > 0 ? (
        <button
          className="stat stat-missing"
          onClick={() => firstMissing && onJumpMissing(firstMissing.date)}
          title="Đến ngày thiếu giờ đầu tiên"
        >
          <span className="stat-label">Còn thiếu</span>
          <span className="stat-value">
            <strong>{fmtHours(s.missing_hours)}</strong> · {s.missing_days} ngày
          </span>
        </button>
      ) : (
        <div className="stat stat-ok">
          <span className="stat-label">Tính đến hôm nay</span>
          <span className="stat-value">
            <strong>Đủ giờ</strong>
          </span>
        </div>
      )}
      <button className="stat stat-leave" onClick={onOpenLeave} title="Xem ngày nghỉ trong năm">
        <span className="stat-label">Nghỉ phép</span>
        <span className="stat-value">
          <strong>{fmtDays(leaveHours / hpd)}</strong> ngày
        </span>
      </button>
      <div className="stat">
        <span className="stat-label">Còn lại</span>
        <span className="stat-value">
          <strong>{ahead}</strong> ngày làm việc
        </span>
      </div>
    </div>
  );
}

/** The month title as a button: opens a year with its twelve months. */
function MonthPicker({
  ym,
  onPick,
}: {
  ym: { year: number; month: number };
  onPick: (year: number, month: number) => void;
}) {
  const [open, setOpen] = useState(false);
  const [closing, setClosing] = useState(false);
  const [year, setYear] = useState(ym.year);
  const box = useRef<HTMLDivElement>(null);
  const now = new Date();

  const close = () => {
    if (!open || closing) return;
    setClosing(true);
    setTimeout(() => {
      setOpen(false);
      setClosing(false);
    }, exitDelay(120));
  };

  useEffect(() => {
    if (!open) return;
    const outside = (e: PointerEvent) => {
      if (!box.current?.contains(e.target as Node)) close();
    };
    const esc = (e: globalThis.KeyboardEvent) => e.key === "Escape" && close();
    document.addEventListener("pointerdown", outside, true);
    document.addEventListener("keydown", esc);
    return () => {
      document.removeEventListener("pointerdown", outside, true);
      document.removeEventListener("keydown", esc);
    };
  });

  return (
    <div className="month-picker" ref={box}>
      <button
        className="nav-btn month-btn"
        aria-label={`Tháng ${ym.month} năm ${ym.year}, chọn tháng khác`}
        aria-expanded={open}
        onClick={() => {
          if (open) return close();
          setYear(ym.year);
          setOpen(true);
        }}
      >
        Tháng {ym.month}, {ym.year}
        <Icon name="chevronDown" size={16} />
      </button>
      {open && (
        <div className={`month-pop${closing ? " is-closing" : ""}`} role="dialog" aria-label="Chọn tháng">
          <div className="month-pop-head">
            <button className="nav-btn icon-only" onClick={() => setYear(year - 1)} aria-label="Năm trước">
              <Icon name="chevronLeft" />
            </button>
            <strong>{year}</strong>
            <button className="nav-btn icon-only" onClick={() => setYear(year + 1)} aria-label="Năm sau">
              <Icon name="chevronRight" />
            </button>
          </div>
          <div className="month-pop-grid">
            {Array.from({ length: 12 }, (_, i) => i + 1).map((m) => (
              <button
                key={m}
                className="month-pop-item"
                aria-pressed={year === ym.year && m === ym.month}
                data-now={year === now.getFullYear() && m === now.getMonth() + 1 ? "" : undefined}
                onClick={() => {
                  onPick(year, m);
                  close();
                }}
              >
                Th {m}
              </button>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}

/**
 * A stable colour per project, so entries of one project look alike: the id
 * spread around the hue wheel by the golden angle (neighbouring ids differ).
 */
function projectHue(id: number): CSSProperties {
  return { "--hue": Math.round((id * 137.508) % 360) } as CSSProperties;
}

function DayCell(props: {
  day: DaySummary;
  hoursPerDay: number;
  isToday: boolean;
  isSelected: boolean;
  onSelect: () => void;
}) {
  const { day, hoursPerDay, isToday, isSelected, onSelect } = props;
  const logged = Math.min(day.hours / hoursPerDay, 1) * 100;
  const dayNum = Number(day.date.slice(8));
  const off = day.status === "weekend" || day.status === "holiday";
  const showHours = day.hours > 0 || day.status === "missing" || day.status === "partial";

  return (
    <button
      role="gridcell"
      data-date={day.date}
      tabIndex={isSelected ? 0 : -1}
      className={`day s-${day.status}${off ? " off" : ""}${isToday ? " today" : ""}`}
      aria-selected={isSelected}
      aria-label={`Ngày ${dayNum}: ${fmtHours(day.hours)}, ${STATUS_LABEL[day.status]}`}
      onClick={onSelect}
    >
      {day.hours > 0 && (
        <span
          className={`day-fill${logged >= 100 ? " is-brim" : ""}`}
          style={{ height: `${logged}%`, "--i": dayNum } as CSSProperties}
          aria-hidden
        />
      )}
      <span className="day-top">
        <span className="day-num">{dayNum}</span>
        {day.status === "holiday" && <span className="day-tag">Lễ</span>}
      </span>
      <span className="day-hours">{showHours && <span className="day-logged">{fmtHours(day.hours)}</span>}</span>
    </button>
  );
}

type PanelMode = "idle" | "report" | "add" | "leave";

function DayPanel(props: {
  day: DaySummary | null;
  settings: Settings;
  onOpenSettings: () => void;
  onOpenHistory: () => void;
  /** After something was written: reload the month. */
  onWritten: () => void;
  ask: DayAsk | null;
  onAskTaken: () => void;
}) {
  const { day, settings, onOpenSettings, onOpenHistory, onWritten, ask, onAskTaken } = props;
  const toast = useToast();
  // An open form stays open, with what was typed, while the user looks at other days and pages.
  const [{ mode, refused }, patch] = useDraft(`panel:${day?.date ?? ""}`, () => ({
    // Browser mock mode can open a composer directly: ?panel=report
    mode:
      import.meta.env.VITE_MOCK === "1"
        ? ((new URLSearchParams(location.search).get("panel") as PanelMode) ?? "idle")
        : ("idle" as PanelMode),
    /** Ops of the open form that Redmine refused: sending the form again replaces them. */
    refused: [] as number[],
  }));
  const setMode = (mode: PanelMode) => patch({ mode, refused: [] });
  /** A form's entries waiting for "Ghi ngay" in the confirmation dialog. */
  const [plan, setPlan] = useState<WritePlan | null>(null);
  /** The tray's quick-match request being run (remounts the report on each). */
  const [quickRun, setQuickRun] = useState(0);
  /** The logged entry whose task is being renamed in place. */
  const [editing, setEditing] = useState<number | null>(null);

  useEffect(() => {
    if (!ask || !day) return;
    onAskTaken();
    if (day.hours >= settings.hours_per_day) {
      toast(`Ngày ${fmtDayShort(day.date)} đã log đủ giờ.`);
      return;
    }
    setMode("report");
    if (ask.panel === "quick") setQuickRun(ask.n);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [ask?.n, !!day]);

  const panel = useRef<HTMLElement>(null);
  const full = !!day && day.hours >= settings.hours_per_day;
  const shown = useRef({ date: day?.date, mode, editing });
  // Opening a form, closing it or finishing the day removes the button in use:
  // go on in the form, on the button that opened it, or on the day's title.
  useEffect(() => {
    const was = shown.current;
    shown.current = { date: day?.date, mode, editing };
    // Showing another day is not opening a form: the grid keeps focus.
    if (!day || was.date !== day.date) return;
    const at = (q: string) => panel.current?.querySelector<HTMLElement>(q);
    const title = at(".panel-title");
    if (mode !== was.mode && mode !== "idle") {
      giveFocus([at(".panel-form textarea, .panel-form input, .panel-form [aria-checked=true]"), title]);
    } else if (mode !== was.mode) {
      giveFocus([at(`[data-opens="${was.mode}"]`), title]);
    } else if (editing === null && was.editing !== null) {
      giveFocus([at(`[data-rename="${was.editing}"]`), title]);
    } else if (full) {
      giveFocus([title]);
    }
  }, [day, mode, editing, full]);

  if (!day) {
    return (
      <aside className="day-panel">
        <p className="muted">Chọn một ngày trên lịch để xem và ghi logtime.</p>
      </aside>
    );
  }

  const hpd = settings.hours_per_day;
  const remaining = Math.max(hpd - day.hours, 0);
  const off = day.status === "weekend" || day.status === "holiday";
  /** A day already full on Redmine is read-only here. */
  const locked = day.hours >= hpd;

  /** Closes the add or leave form, sent or cancelled: nothing of it is kept. */
  const dropForm = () => {
    clearDraft(addSlot(day.date));
    clearDraft(leaveSlot(day.date));
    setMode("idle");
  };

  const closed = (batch: Batch | null) => {
    setPlan(null);
    const ok = batch?.ops.filter((o) => isMainOp(o) && o.status === "done").length ?? 0;
    if (!batch) return;
    if (ok === 0) return patch({ refused: Object.values(failedOps(batch)) });
    const { verb, noun } = batchWhat(batch.ops);
    // Renaming a task leaves a form that is open next to it alone.
    if (noun !== "task") dropForm();
    setEditing(null);
    onWritten();
    toast(
      noun === "task"
        ? `Đã đổi tên task trên Redmine.`
        : `Đã ${verb} ${ok} ${noun} ngày ${fmtDayShort(day.date)} lên Redmine.`,
    );
  };
  /** Leave issues follow HR's naming, so they are not renamed here. */
  const leaveProjects = new Set(settings.leave_types.map((t) => t.project_id));
  const recurring = recurringDue(settings, day);
  const recurringHours = recurring.reduce((s, r) => s + r.hours, 0);

  return (
    <aside ref={panel} className="day-panel">
      <header className="panel-head">
        <h2 className="panel-title" tabIndex={-1}>
          {fmtDayLong(day.date)}
        </h2>
        <p className={`status-pill s-${day.status}`}>{STATUS_LABEL[day.status]}</p>
        <div className="panel-meter">
          <div className="panel-numbers">
            <span>
              <strong>{fmtHours(day.hours)}</strong> / {fmtHours(hpd)}
            </span>
            {remaining > 0 && !off && <span className="muted">còn trống {fmtHours(remaining)}</span>}
          </div>
          <QuotaRail existing={day.hours} planned={0} quota={hpd} />
        </div>
      </header>

      {!locked && mode === "report" && (
        <DayReport
          key={quickRun}
          date={day.date}
          settings={settings}
          autoQuick={quickRun > 0}
          onClose={() => setMode("idle")}
          onWritten={onWritten}
          onOpenHistory={onOpenHistory}
          onOpenSettings={onOpenSettings}
        />
      )}

      {!locked && mode === "add" && (
        <section className="panel-block panel-form">
          <header className="block-head">
            <h3>Ghi logtime vào issue</h3>
          </header>
          <AddEntryForm
            date={day.date}
            settings={settings}
            remainingHours={remaining}
            onAdd={(items, subtasks) => setPlan({ items, subtasks, replaces: refused })}
            onCancel={dropForm}
          />
        </section>
      )}

      {!locked && mode === "leave" && (
        <section className="panel-block panel-form">
          <header className="block-head">
            <h3>Xin nghỉ ngày {fmtDayShort(day.date)}</h3>
          </header>
          <LeaveForm
            date={day.date}
            settings={settings}
            onOpenSettings={onOpenSettings}
            onCancel={dropForm}
            onAdd={(item, subtask) => setPlan({ items: [item], subtasks: [subtask], replaces: refused })}
          />
        </section>
      )}

      {!locked && mode === "idle" && (
        <section className="panel-block panel-actions">
          <button className="btn primary" data-opens="report" onClick={() => setMode("report")}>
            <Icon name="report" size={16} />
            Nhập báo cáo ngày này
          </button>
          <button className="btn" data-opens="add" onClick={() => setMode("add")}>
            <Icon name="plus" size={16} />
            Ghi logtime vào issue
          </button>
          {recurring.length > 0 && (
            <button
              className="btn"
              onClick={() => setPlan({ items: recurring.map((r) => recurringItem(r, settings)), subtasks: [] })}
              title={recurring.map((r) => `${r.label}: ${fmtHours(r.hours)}`).join("\n")}
            >
              <Icon name="recurring" size={16} />
              {recurring.length === 1
                ? `Ghi ${subjectOf(recurring[0].label)} (${fmtHours(recurringHours)})`
                : `Ghi ${recurring.length} việc lặp lại (${fmtHours(recurringHours)})`}
            </button>
          )}
          {!off && (
            <button className="btn" data-opens="leave" onClick={() => setMode("leave")}>
              <Icon name="leave" size={16} />
              Xin nghỉ ngày này
            </button>
          )}
        </section>
      )}

      <section className="panel-block">
        <header className="block-head">
          <h3>Đã log trên Redmine</h3>
        </header>
        {day.entries.length === 0 ? (
          <p className="muted">Chưa có logtime ngày này.</p>
        ) : (
          <ul className="entries">
            {day.entries.map((e) => {
              const parent = e.issue?.parent;
              const title = e.issue?.subject ?? (e.issue ? `Issue #${e.issue.id}` : e.project.name);
              const note = e.comments?.trim();
              if (editing === e.id) {
                return (
                  <li key={e.id} className="entry is-editing" style={projectHue(e.project.id)}>
                    <div className="entry-context">
                      <span className="entry-project">{e.project.name}</span>
                      {parent && <span className="entry-parent">{parent.subject ?? `#${parent.id}`}</span>}
                    </div>
                    <RenameTask
                      entry={e}
                      onSave={(rename) => setPlan({ items: [], subtasks: [], renames: [rename] })}
                      onCancel={() => setEditing(null)}
                    />
                  </li>
                );
              }
              return (
                <li key={e.id} className="entry" style={projectHue(e.project.id)}>
                  {/* Where the task sits: the project, then its parent task. */}
                  <div className="entry-context">
                    <span className="entry-project">{e.project.name}</span>
                    {parent && <span className="entry-parent">{parent.subject ?? `#${parent.id}`}</span>}
                  </div>
                  <div className="entry-line">
                    <span className="entry-title">{title}</span>
                    <span className="entry-hours">{fmtHours(e.hours)}</span>
                  </div>
                  <div className="entry-meta">
                    {e.issue && <span>#{e.issue.id}</span>}
                    <span>{e.activity.name}</span>
                  </div>
                  {note && !title.toLowerCase().includes(note.toLowerCase()) && <p className="entry-comment">{note}</p>}
                  {/* Logged work stays as it is; only its task (issue) can be renamed. */}
                  {e.issue && !leaveProjects.has(e.project.id) && (
                    <div className="entry-actions">
                      <button
                        className="nav-btn icon-only"
                        data-rename={e.id}
                        onClick={() => setEditing(e.id)}
                        disabled={editing !== null || !!plan}
                        aria-label={`Đổi tên task ${title}`}
                        title="Đổi tên task"
                      >
                        <Icon name="edit" />
                      </button>
                    </div>
                  )}
                </li>
              );
            })}
          </ul>
        )}
      </section>

      {plan && (
        <WriteDialog plan={plan} redmineUrl={settings.redmine_url} onClose={closed} onOpenHistory={onOpenHistory} />
      )}
    </aside>
  );
}

/** The selected day's report, analysed and written without leaving the calendar. */
function DayReport(props: {
  date: string;
  settings: Settings;
  onClose: () => void;
  onWritten: () => void;
  onOpenHistory: () => void;
  onOpenSettings: () => void;
  /** Opened from the tray: fetch the day's Google Chat messages and quick-match them. */
  autoQuick?: boolean;
}) {
  const { date, settings, autoQuick, onClose, onWritten, onOpenHistory, onOpenSettings } = props;
  const f = useReportFlow(date, settings);
  const { ai, view } = f;
  const [fetching, setFetching] = useState(false);
  const [importing, setImporting] = useState(false);
  const started = useRef(false);

  const quickWith = (blocks: string[]) => {
    const { text } = appendBlocks(f.text, blocks);
    f.setText(text);
    f.quick(text);
  };

  // From the remembered group without asking; the picker when that cannot run.
  useEffect(() => {
    if (!autoQuick || !f.restored || started.current) return;
    started.current = true;
    setFetching(true);
    dayChatBlocks(date)
      .then((blocks) => (blocks ? quickWith(blocks) : setImporting(true)))
      .finally(() => setFetching(false));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [autoQuick, f.restored]);
  const busy = ai.running || fetching;
  const section = useRef<HTMLElement>(null);
  useRunFocus(section, ai.running, !!view);

  return (
    <section ref={section} className="panel-block panel-form day-report">
      <header className="block-head">
        <h3>Báo cáo ngày {fmtDayShort(date)}</h3>
        <button className="link" onClick={onClose} disabled={busy}>
          Đóng
        </button>
      </header>
      <textarea
        className="day-report-text"
        rows={4}
        value={f.text}
        onChange={(e) => f.setText(e.target.value)}
        placeholder={"- Sửa feedback công nợ\n- Review Module Sự kiện"}
        disabled={busy}
        aria-label={`Báo cáo ngày ${fmtDayShort(date)}`}
      />
      <p className="hint">Mỗi dòng một việc. Việc đã log của ngày này sẽ tự bỏ qua.</p>
      <div className="row">
        <button className="btn primary" onClick={f.analyze} disabled={busy || !f.text.trim()}>
          {ai.running ? "Đang phân tích…" : view ? "Phân tích lại" : "Phân tích bằng AI"}
        </button>
        <button
          className="btn"
          onClick={() => f.quick()}
          disabled={busy || !f.text.trim()}
          title="Không dùng AI: khớp các dòng với những việc bạn đã ghi trước đây"
        >
          Khớp nhanh
        </button>
      </div>
      {fetching && <p className="hint">Đang lấy tin nhắn Google Chat ngày {fmtDayShort(date)}…</p>}
      <AiLog ai={ai} />

      {view && <ReportResult f={f} settings={settings} compact onWritten={onWritten} onOpenHistory={onOpenHistory} />}

      {importing && (
        <GchatImport
          from={date}
          to={date}
          onClose={() => setImporting(false)}
          onOpenSettings={() => {
            setImporting(false);
            onOpenSettings();
          }}
          onInsert={(blocks) => {
            setImporting(false);
            quickWith(blocks);
          }}
        />
      )}
    </section>
  );
}
