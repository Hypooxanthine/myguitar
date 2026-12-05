// When the focus ring shows. The WebView shows it on any key pressed while
// an element has the focus, even after a click and for a key that does
// nothing there, such as F11. Here it shows only where a key moved the
// focus, as Tab does; a click hides it.

/** Marks the root with `data-focus-ring` while the focus was last moved by
 * the keyboard; returns a function that stops following. */
export function trackFocusRing(doc: Document): () => void {
  const root = doc.documentElement;
  let keyboard = false;
  const onkeydown = (event: KeyboardEvent) => {
    // Alt+Tab and the like leave the window: no focus moves inside.
    keyboard = !event.ctrlKey && !event.altKey && !event.metaKey;
  };
  const onpointerdown = () => {
    keyboard = false;
    delete root.dataset.focusRing;
  };
  const onfocusin = () => {
    if (keyboard) root.dataset.focusRing = "";
    else delete root.dataset.focusRing;
  };
  doc.addEventListener("keydown", onkeydown, true);
  doc.addEventListener("pointerdown", onpointerdown, true);
  doc.addEventListener("focusin", onfocusin, true);
  return () => {
    doc.removeEventListener("keydown", onkeydown, true);
    doc.removeEventListener("pointerdown", onpointerdown, true);
    doc.removeEventListener("focusin", onfocusin, true);
  };
}
