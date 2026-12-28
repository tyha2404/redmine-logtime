import { useEffect, useState } from "react";
import { api, errorText, type ApiCall, type Batch, type WritePlan } from "./api";
import { batchWhat, describeOp, fmtDayLong, fmtDayShort, fmtHours, isMainOp, targetLabel } from "./fmt";
import { refusedSubtasks, SubtaskFieldInputs, SubtaskFieldsNote, showValue, useSubtaskFields } from "./SubtaskFields";
import { useModal } from "./useModal";
import { afterRejected, type Phase } from "./writePhase";

/** "3 logtime, 26/10–28/10" or "Đổi tên #77": the batch name in the history. */
export function batchLabel(plan: WritePlan): string {
  const renames = plan.renames ?? [];
  const parts: string[] = [];
  if (plan.items.length) {
    const dates = plan.items.map((i) => i.date).sort();
    const span =
      dates[0] === dates.at(-1) ? fmtDayShort(dates[0]) : `${fmtDayShort(dates[0])}–${fmtDayShort(dates.at(-1)!)}`;
    parts.push(`${plan.items.length} logtime, ${span}`);
  }
  if (renames.length) parts.push(`Đổi tên ${renames.map((r) => `#${r.issue_id}`).join(", ")}`);
  return parts.join("; ");
}

function hostOf(url: string): string {
  try {
    return new URL(url).host;
  } catch {
    return url;
  }
}

interface Props {
  plan: WritePlan;
  redmineUrl: string;
  /** Called once the dialog closes, with the batch when anything was sent. */
  onClose: (batch: Batch | null) => void;
  onOpenHistory?: () => void;
}

/**
 * The last step before Redmine: what will be created and logged, an explicit
 * "Ghi ngay", then live progress and failures with a retry.
 */
export default function WriteDialog({ plan, redmineUrl, onClose, onOpenHistory }: Props) {
  const [phase, setPhase] = useState<Phase>({ kind: "confirm" });
  const [ack, setAck] = useState(false);
  const [preview, setPreview] = useState<ApiCall[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const running = phase.kind === "running";
  const finish = () => onClose(phase.kind === "done" ? phase.batch : null);
  const { close, ...modal } = useModal(finish, running);

  const newSubtasks = plan.subtasks.filter((s) =>
    plan.items.some((i) => i.target.type === "new_subtask" && i.target.key === s.key),
  );
  // Before writing: fields known to be needed, unless they were chosen already. After a refusal: the fields it names.
  const fields = useSubtaskFields(
    phase.kind === "confirm"
      ? newSubtasks.filter((s) => !s.custom_fields?.length).map((subtask) => ({ subtask, error: null }))
      : phase.kind === "done"
        ? refusedSubtasks(phase.batch.ops)
        : [],
  );
  const fullPlan: WritePlan = {
    ...plan,
    subtasks: plan.subtasks.map((s) => (fields.values[s.key] ? { ...s, custom_fields: fields.values[s.key] } : s)),
  };
  useEffect(() => setPreview(null), [fields.values]);
  const renames = plan.renames ?? [];
  const total = plan.items.reduce((s, i) => s + i.hours, 0);
  const byDate = [...new Set(plan.items.map((i) => i.date))].sort();
  const asks = [
    plan.items.length ? (
      <>
        ghi <strong>{plan.items.length} logtime</strong>, tổng <strong>{fmtHours(total)}</strong>
      </>
    ) : null,
    renames.length ? (
      <>
        đổi tên <strong>{renames.length} task</strong>
      </>
    ) : null,
  ].filter(Boolean);

  /** Runs a write or retry, showing each op as Redmine answers. */
  const run = async (start: Phase & { kind: "running" }, call: () => Promise<Batch>) => {
    setError(null);
    setPhase(start);
    const unlisten = await api.onProgress((e) =>
      setPhase((p) => {
        if (p.kind !== "running") return p;
        const i = p.ops.findIndex((o) => o.id === e.op.id);
        const ops = i < 0 ? [...p.ops, e.op] : p.ops.map((o, j) => (j === i ? e.op : o));
        return { ...p, ops };
      }),
    );
    try {
      const batch = await call();
      setPhase({ kind: "done", batch });
    } catch (e) {
      setError(errorText(e));
      setPhase(afterRejected);
    } finally {
      unlisten();
    }
  };

  const write = () => run({ kind: "running", what: "write", ops: [] }, () => api.writePlan(fullPlan, batchLabel(plan)));

  const showPreview = async () => {
    if (preview) return setPreview(null);
    try {
      setPreview(await api.previewPlan(fullPlan));
    } catch (e) {
      setError(`Không xem trước được: ${errorText(e)}`);
    }
  };

  const ops = phase.kind === "running" ? phase.ops : phase.kind === "done" ? phase.batch.ops : [];
  const entries = ops.filter(isMainOp);
  const ok = entries.filter((o) => o.status === "done").length;
  const failed = entries.filter((o) => o.status === "failed").length;
  const { verb, noun } = batchWhat(phase.kind === "done" ? phase.batch.ops : ops);

  return (
    <dialog {...modal} className="confirm-dialog write-dialog" aria-labelledby="write-title">
      {phase.kind === "confirm" ? (
        <>
          <h2 id="write-title">{plan.items.length ? "Ghi lên Redmine?" : "Đổi tên task trên Redmine?"}</h2>
          <p>
            Sẽ{" "}
            {asks.map((a, i) => (
              <span key={i}>
                {i === 0 ? "" : i === asks.length - 1 ? " và " : ", "}
                {a}
              </span>
            ))}{" "}
            trên <strong>{hostOf(redmineUrl)}</strong>.
          </p>

          <div className="write-body">
            {renames.length > 0 && (
              <table className="write-table">
                <tbody>
                  {renames.map((r) => (
                    <tr key={r.issue_id}>
                      <th scope="row">#{r.issue_id}</th>
                      <td>
                        <span className="write-kind">Tên mới</span> {r.after.trim()}
                        <span className="write-comment">Tên cũ: {r.before}</span>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}
            {newSubtasks.length > 0 && (
              <section className="write-subtasks">
                <h3>Tạo {newSubtasks.length} task con mới</h3>
                <ul>
                  {newSubtasks.map((s) => (
                    <li key={s.key}>
                      <strong>{s.subject}</strong>
                      <span className="muted">
                        {" "}
                        dưới #{s.parent_id} {s.parent_subject}
                      </span>
                      {s.custom_fields?.map((v) => (
                        <span key={v.id} className="write-comment">
                          {v.name}: {showValue(v.value)}
                        </span>
                      ))}
                      <SubtaskFieldInputs subtaskKey={s.key} state={fields} />
                    </li>
                  ))}
                </ul>
              </section>
            )}

            {plan.items.length > 0 && (
              <table className="write-table">
                <tbody>
                  {byDate.map((date) =>
                    plan.items
                      .filter((i) => i.date === date)
                      .map((i, n, day) => (
                        <tr key={i.id}>
                          {n === 0 && (
                            <th scope="row" rowSpan={day.length}>
                              {fmtDayLong(date)}
                            </th>
                          )}
                          <td>
                            {targetLabel(i, plan)}
                            {i.comments && i.comments !== targetLabel(i, plan) && (
                              <span className="write-comment">{i.comments}</span>
                            )}
                          </td>
                          <td className="write-hours">{fmtHours(i.hours)}</td>
                        </tr>
                      )),
                  )}
                </tbody>
              </table>
            )}
          </div>

          <SubtaskFieldsNote state={fields} refused={false} />
          {newSubtasks.length > 0 && (
            <label className="check write-ack">
              <input type="checkbox" checked={ack} onChange={(e) => setAck(e.target.checked)} />
              <span>Tôi hiểu task con đã tạo không xoá được bằng app này.</span>
            </label>
          )}

          <button className="link write-preview-toggle" onClick={showPreview}>
            {preview ? "Ẩn request" : "Xem request sẽ gửi"}
          </button>
          {preview && (
            <pre className="write-preview">
              {preview.map((c) => `${c.method} ${c.path}\n${JSON.stringify(c.body, null, 2)}`).join("\n\n")}
            </pre>
          )}
          {error && (
            <p className="notice error" role="alert">
              Chưa ghi được: {error}
            </p>
          )}

          <div className="confirm-dialog-actions">
            <button className="btn ghost" onClick={() => close()}>
              Huỷ
            </button>
            <button
              className="btn primary"
              disabled={(newSubtasks.length > 0 && !ack) || fields.loading || fields.missing}
              onClick={write}
              autoFocus
            >
              {plan.items.length ? "Ghi ngay" : "Đổi tên ngay"}
            </button>
          </div>
        </>
      ) : (
        <>
          <h2 id="write-title">
            {phase.kind === "running"
              ? { write: "Đang ghi lên Redmine…", retry: "Đang ghi lại phần lỗi…" }[phase.what]
              : failed
                ? `Đã ${verb} ${ok}/${entries.length} ${noun}, ${failed} mục lỗi`
                : `Đã ${verb} ${ok} ${noun} trên Redmine`}
          </h2>
          {phase.kind === "done" && failed > 0 && (
            <p>Sửa nguyên nhân bên dưới rồi bấm Thử lại, hoặc đóng để chỉnh lại.</p>
          )}

          <div className="write-body">
            {ops.length === 0 ? (
              <p className="muted">Đang bắt đầu…</p>
            ) : (
              <ol className="progress">
                {ops.map((op) => (
                  <li key={op.id} className={`op is-${op.status}`}>
                    <span className="op-mark" aria-hidden>
                      {{ done: "✓", failed: "✕", undone: "↺", replaced: "↷", pending: "…", running: "…" }[op.status]}
                    </span>
                    <span>
                      {describeOp(op, ops)}
                      {op.error && <span className="op-error">{op.error}</span>}
                      {op.payload.op === "create_subtask" && op.status === "failed" && (
                        <SubtaskFieldInputs subtaskKey={op.payload.key} state={fields} />
                      )}
                    </span>
                  </li>
                ))}
              </ol>
            )}
          </div>
          {error && (
            <p className="notice error" role="alert">
              Chưa ghi lại được: {error}
            </p>
          )}

          {phase.kind === "done" && refusedSubtasks(phase.batch.ops).length > 0 && (
            <SubtaskFieldsNote state={fields} refused />
          )}
          {phase.kind === "done" && (
            <div className="confirm-dialog-actions">
              {onOpenHistory && (
                <button
                  className="btn ghost"
                  onClick={() =>
                    close(() => {
                      finish();
                      onOpenHistory();
                    })
                  }
                >
                  Xem lịch sử ghi
                </button>
              )}
              {failed > 0 && (
                <button
                  className="btn"
                  disabled={fields.loading || fields.missing}
                  onClick={() =>
                    run({ kind: "running", what: "retry", ops: phase.batch.ops, batch: phase.batch }, () =>
                      api.retryBatch(phase.batch.id, fields.values),
                    )
                  }
                >
                  Thử lại phần lỗi
                </button>
              )}
              <button className="btn primary" onClick={() => close()} autoFocus>
                Đóng
              </button>
            </div>
          )}
        </>
      )}
    </dialog>
  );
}
