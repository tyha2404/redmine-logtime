import assert from "node:assert/strict";
import { test } from "node:test";
import { focusLost, giveFocus, openerOf, trackFocus } from "../src/focus.ts";

/** Just enough of a document: one focused element, and listeners fired by hand. */
function page() {
  const on = {};
  const doc = {
    body: { isConnected: true },
    addEventListener: (type, f) => (on[type] = f),
    fire: (type, target) => on[type]({ target }),
  };
  doc.activeElement = doc.body;
  const control = (props = {}) => {
    const el = { isConnected: true, disabled: false, closest: () => el, ...props };
    el.focus = () => (doc.activeElement = el);
    return el;
  };
  return { doc, control };
}

test("focus goes to the first control that can take it", () => {
  const { doc, control } = page();
  const [removed, disabled, ok] = [control({ isConnected: false }), control({ disabled: true }), control()];
  assert.equal(giveFocus([null, removed, disabled, ok, control()], doc), true);
  assert.equal(doc.activeElement, ok);
});

test("focus is not taken from where the user went meanwhile", () => {
  const { doc, control } = page();
  const elsewhere = control();
  doc.activeElement = elsewhere;
  giveFocus([control()], doc);
  assert.equal(doc.activeElement, elsewhere);
});

test("a control that was removed or disabled no longer holds focus", () => {
  const { doc, control } = page();
  assert.equal(focusLost(doc), true);
  doc.activeElement = control();
  assert.equal(focusLost(doc), false);
  doc.activeElement.disabled = true;
  assert.equal(focusLost(doc), true);
});

test("a dialog's opener is known even when it was disabled, or clicked without taking focus", () => {
  const { doc, control } = page();
  trackFocus(doc);
  const write = control();
  doc.fire("focusin", write);
  doc.activeElement = write;
  assert.equal(openerOf(doc), write);
  // "Đang chuẩn bị…" disables the button before the dialog opens.
  doc.activeElement = doc.body;
  assert.equal(openerOf(doc), write);
  // WebKit on macOS does not focus a clicked button.
  const clicked = control();
  doc.fire("pointerdown", { closest: () => clicked });
  assert.equal(openerOf(doc), clicked);
});
