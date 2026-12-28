import { useCallback, useState, useSyncExternalStore } from "react";
import { onDraftChange, patchDraft, readDraft, type Patch } from "./drafts";

/**
 * Like `useState` for an object, kept by `slot` while the app runs: mounting
 * the same slot again shows it as the user left it. `clearDraft(slot)` goes
 * back to `empty`.
 */
export function useDraft<T extends object>(slot: string, empty: T | (() => T)) {
  const [start] = useState(empty);
  const draft = useSyncExternalStore(onDraftChange, () => readDraft(slot, start));
  const patch = useCallback((p: Patch<T>) => patchDraft(slot, start, p), [slot, start]);
  return [draft, patch] as const;
}
