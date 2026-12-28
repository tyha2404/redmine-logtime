import { useEffect, useRef, type RefObject } from "react";
import { giveFocus } from "./focus";

/**
 * Keeps keyboard focus in a report `box` whose controls come and go: on
 * "Huỷ" while an analysis runs (its button is disabled then), on the result
 * when it ends, and back on the text once the result is closed.
 */
export function useRunFocus(box: RefObject<HTMLElement | null>, running: boolean, hasResult: boolean) {
  const before = useRef({ running, hasResult });
  useEffect(() => {
    const was = before.current;
    before.current = { running, hasResult };
    const at = (q: string) => box.current?.querySelector<HTMLElement>(q);
    if (running && !was.running) giveFocus([at(".ai-log button")]);
    // The result is shown right after the run ends.
    else if (was.running && !running)
      setTimeout(() => giveFocus([at(".composer-result"), at(".btn.primary"), at("textarea")]));
    else if (was.hasResult && !hasResult) giveFocus([at("textarea")]);
  }, [box, running, hasResult]);
}
