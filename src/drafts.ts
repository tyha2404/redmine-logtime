/** What the user typed or corrected, by slot (the report page, a day's form…). */
export type Patch<T> = Partial<T> | ((draft: T) => Partial<T>);

/** Lives outside React, so leaving the page or picking another day does not lose it. */
const drafts = new Map<string, unknown>();
const subs = new Set<() => void>();

const changed = () => subs.forEach((f) => f());

/** The slot's draft, or `empty` itself when nothing was changed yet. */
export function readDraft<T>(slot: string, empty: T): T {
  return drafts.has(slot) ? (drafts.get(slot) as T) : empty;
}

export function patchDraft<T>(slot: string, empty: T, patch: Patch<T>): void {
  const draft = readDraft(slot, empty);
  drafts.set(slot, { ...draft, ...(typeof patch === "function" ? patch(draft) : patch) });
  changed();
}

export function clearDraft(slot: string): void {
  drafts.delete(slot);
  changed();
}

/** Forgets everything, e.g. when the app moves to another Redmine. */
export function clearDrafts(): void {
  drafts.clear();
  changed();
}

export function onDraftChange(f: () => void): () => void {
  subs.add(f);
  return () => {
    subs.delete(f);
  };
}
