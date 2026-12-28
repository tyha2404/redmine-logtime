type Candidate = HTMLElement | null | undefined;

/** The control last focused or pressed, in case it cannot hold focus any more. */
let last: HTMLElement | null = null;

const usable = (el: Candidate): el is HTMLElement => !!el?.isConnected && !(el as HTMLButtonElement).disabled;

/** Nothing usable has focus: its control was removed or disabled, so Tab would restart from the top. */
export function focusLost(doc: Document = document): boolean {
  const el = doc.activeElement as HTMLElement | null;
  return el === doc.body || !usable(el);
}

/** Focuses the first control that can take it, unless the user has moved on to another one. */
export function giveFocus(candidates: Candidate[], doc: Document = document): boolean {
  if (!focusLost(doc)) return false;
  const el = candidates.find(usable);
  // A region (tabindex -1) only marks where Tab goes on from; the page should not jump to it.
  el?.focus({ preventScroll: el.tabIndex < 0 });
  return !!el;
}

/** Remembers what the user last focused or pressed. Once, when the app starts. */
export function trackFocus(doc: Document = document): void {
  doc.addEventListener("focusin", (e) => (last = e.target as HTMLElement), true);
  doc.addEventListener(
    "pointerdown",
    (e) => {
      const control = (e.target as Element).closest?.<HTMLElement>("button, a, input, select, textarea");
      if (control) last = control;
    },
    true,
  );
}

/** What opened a dialog. WebKit does not focus a clicked button, and a button may be disabled meanwhile. */
export function openerOf(doc: Document = document): HTMLElement | null {
  return focusLost(doc) ? last : (doc.activeElement as HTMLElement);
}
