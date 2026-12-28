import { useEffect, useMemo, useState } from "react";
import { api, errorText, type CustomField, type FieldRequest, type Op, type SubtaskFields } from "./api";

/** Failed sub-tasks of a batch, to ask for the fields Redmine refused them for. */
export function refusedSubtasks(ops: Op[]): FieldRequest[] {
  return ops.flatMap((o) =>
    o.payload.op === "create_subtask" && o.status === "failed" ? [{ subtask: o.payload, error: o.error }] : [],
  );
}

/** Sub-task key → parent id, for a list of requests as JSON. */
const parentsOf = (wanted: string) =>
  new Map((JSON.parse(wanted) as FieldRequest[]).map((r) => [r.subtask.key, r.subtask.parent_id]));

/** Values by sub-task, parent and field: another parent brings its own suggestion. */
export type PickedFields = Record<string, string | string[]>;

/** The custom fields these sub-tasks need and the values picked for them; `kept` holds the picks elsewhere. */
export function useSubtaskFields(
  requests: FieldRequest[],
  kept?: [PickedFields, (change: (p: PickedFields) => PickedFields) => void],
) {
  const wanted = JSON.stringify(requests);
  const [round, setRound] = useState(0);
  const lookup = `${round}:${wanted}`;
  const [found, setFound] = useState<{
    lookup: string;
    wanted: string;
    rows: SubtaskFields[];
    error: string | null;
  } | null>(null);
  const own = useState<PickedFields>({});
  const [picked, setPicked] = kept ?? own;

  useEffect(() => {
    const list = JSON.parse(wanted) as FieldRequest[];
    if (!list.length) return;
    let stale = false;
    const done = (rows: SubtaskFields[], error: string | null) => {
      if (!stale) setFound({ lookup, wanted, rows, error });
    };
    api.subtaskFields(list).then(
      (rows) => done(rows, null),
      (e) => done([], errorText(e)),
    );
    return () => {
      stale = true;
    };
  }, [wanted, lookup]);

  const { rows, values } = useMemo(() => {
    const parents = parentsOf(wanted);
    // While a new lookup runs, sub-tasks that did not change keep their fields.
    const before = found ? parentsOf(found.wanted) : null;
    const rows = (found?.rows ?? []).filter((r) => parents.has(r.key) && parents.get(r.key) === before?.get(r.key));
    // A pick that is no longer offered (Redmine refused it) does not count.
    const pickOf = (key: string, id: number) => {
      const pick = picked[`${key}|${parents.get(key)}|${id}`];
      const options = rows.find((r) => r.key === key)?.fields.find((f) => f.id === id)?.options ?? [];
      return !options.length || options.some((o) => showValue(o.value) === showValue(pick ?? "")) ? pick : undefined;
    };
    // With nothing to suggest, one pick fills the parent's other sub-tasks.
    const sibling = (key: string, id: number) =>
      rows
        .filter((r) => parents.get(r.key) === parents.get(key))
        .map((r) => pickOf(r.key, id))
        .find((v) => v?.length);
    const values: Record<string, CustomField[]> = {};
    for (const row of rows)
      values[row.key] = row.fields.map((f) => ({
        id: f.id,
        name: f.name,
        value: pickOf(row.key, f.id) ?? f.value ?? sibling(row.key, f.id) ?? "",
      }));
    return { rows, values };
  }, [found, picked, wanted]);

  const loading = requests.length > 0 && found?.lookup !== lookup;
  return {
    rows,
    values,
    loading,
    error: loading ? null : (found?.error ?? null),
    /** Some field still has no value. */
    missing: Object.values(values).some((fields) => fields.some((f) => !f.value.length)),
    pick: (key: string, id: number, value: string | string[]) =>
      setPicked((p) => ({ ...p, [`${key}|${parentsOf(wanted).get(key)}|${id}`]: value })),
    /** Looks again, e.g. after a write showed which fields Redmine requires. */
    reload: () => setRound((n) => n + 1),
  };
}

/** Loading and lookup problems; `refused` = Redmine has just refused these sub-tasks. */
export function SubtaskFieldsNote({
  state,
  refused,
}: {
  state: ReturnType<typeof useSubtaskFields>;
  refused: boolean;
}) {
  if (state.loading) return <p className="muted small">Đang tìm các trường bắt buộc của task con…</p>;
  if (state.error) return <p className="notice error">Không đọc được trường của task con: {state.error}</p>;
  if (refused && state.rows.length === 0)
    return <p className="muted small">Không tìm thấy trường bị báo thiếu trên các issue tương tự để chọn giá trị.</p>;
  return null;
}

export const showValue = (v: string | string[]) => (Array.isArray(v) ? v.join(", ") : v);

/** One control per required field of a sub-task; nothing when it needs none. */
export function SubtaskFieldInputs({
  subtaskKey,
  state,
  disabled = false,
}: {
  subtaskKey: string;
  state: ReturnType<typeof useSubtaskFields>;
  disabled?: boolean;
}) {
  const row = state.rows.find((r) => r.key === subtaskKey);
  if (!row) return null;
  return (
    <span className="subtask-fields">
      {row.fields.map((f) => {
        const value = state.values[subtaskKey].find((v) => v.id === f.id)!.value;
        // A remembered value may not be among the similar issues any more.
        const options = [...f.options];
        if (f.value?.length && !options.some((o) => showValue(o.value) === showValue(f.value!)))
          options.unshift({ value: f.value, issue_id: null });
        return (
          <label key={f.id}>
            <span>{f.name}</span>
            {options.length ? (
              <select
                disabled={disabled}
                value={options.findIndex((o) => showValue(o.value) === showValue(value))}
                onChange={(e) => state.pick(subtaskKey, f.id, options[Number(e.target.value)].value)}
              >
                {!value.length && (
                  <option value={-1} disabled>
                    Chọn {f.name}
                  </option>
                )}
                {options.map((o, i) => (
                  <option key={i} value={i}>
                    {showValue(o.value)}
                  </option>
                ))}
              </select>
            ) : (
              <input
                disabled={disabled}
                value={showValue(value)}
                onChange={(e) => state.pick(subtaskKey, f.id, e.target.value)}
              />
            )}
          </label>
        );
      })}
    </span>
  );
}
