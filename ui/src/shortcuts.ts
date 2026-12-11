// The keyboard shortcuts of the metronome, the viewer and the History.

/** What a shortcut does: the same action as its button. */
export type Command =
  { type: "nudge"; delta: number } | { type: "tap" } | { type: "toggle" };

const ARROWS = new Map([
  ["ArrowUp", 1],
  ["ArrowRight", 1],
  ["ArrowDown", -1],
  ["ArrowLeft", -1],
]);

type Keys = Pick<
  KeyboardEvent,
  "key" | "shiftKey" | "ctrlKey" | "altKey" | "metaKey" | "repeat"
>;

/** Whether Ctrl, Alt or the Windows key is held: such combinations
 * belong to the system and the WebView, never to a shortcut. */
function combined(event: Keys): boolean {
  return event.ctrlKey || event.altKey || event.metaKey;
}

/** The metronome command of a key press, if it is a shortcut. */
export function shortcut(event: Keys): Command | null {
  if (combined(event)) return null;
  const sign = ARROWS.get(event.key);
  if (sign !== undefined) {
    return { type: "nudge", delta: sign * (event.shiftKey ? 5 : 1) };
  }
  // Holding Space or T must not start and stop, or tap, over and over.
  if (event.shiftKey || event.repeat) return null;
  if (event.key === " ") return { type: "toggle" };
  if (event.key.toLowerCase() === "t") return { type: "tap" };
  return null;
}

/** What a viewer shortcut does: the same action as its button. */
export type PageCommand = {
  type: "firstPage" | "previousPage" | "nextPage" | "lastPage";
};

const PAGE_KEYS = new Map<string, PageCommand["type"]>([
  ["ArrowLeft", "previousPage"],
  ["PageUp", "previousPage"],
  ["ArrowRight", "nextPage"],
  ["PageDown", "nextPage"],
  ["Home", "firstPage"],
  ["End", "lastPage"],
]);

/** The viewer command of a key press, if it is a shortcut. Held keys turn
 * page after page. */
export function pageShortcut(event: Keys): PageCommand | null {
  if (combined(event) || event.shiftKey) return null;
  const type = PAGE_KEYS.get(event.key);
  return type ? { type } : null;
}

/** Whether a key press starts or stops the Autoscroll: Space alone. A
 * held Space counts too, so that it never scrolls the page. */
export function autoscrollShortcut(event: Keys): boolean {
  return event.key === " " && !combined(event) && !event.shiftKey;
}

/** What a viewer zoom shortcut does: the same action as its button. */
export type ZoomCommand =
  | { type: "zoomIn" }
  | { type: "zoomOut" }
  | { type: "setZoom"; zoom: "wholePage" };

/** The viewer zoom command of a key press with Ctrl, if it is a shortcut.
 * Shift is allowed: "+" needs it on many layouts. Ctrl+0 is read from the
 * key's place, as "0" needs Shift on a French layout. */
export function zoomShortcut(
  event: Keys & Pick<KeyboardEvent, "code">,
): ZoomCommand | null {
  if (!event.ctrlKey || event.altKey || event.metaKey) return null;
  if (event.key === "+" || event.key === "=") return { type: "zoomIn" };
  if (event.key === "-") return { type: "zoomOut" };
  if (event.code === "Digit0" || event.code === "Numpad0") {
    return { type: "setZoom", zoom: "wholePage" };
  }
  return null;
}

/** What an Undo or Redo shortcut does. */
export type EditCommand = { type: "undo" | "redo" };

/** The Undo or Redo command of a key press: Ctrl+Z undoes, Ctrl+Y and
 * Ctrl+Shift+Z redo, read from the key typed whatever the layout. */
export function editShortcut(event: Keys): EditCommand | null {
  if (!event.ctrlKey || event.altKey || event.metaKey) return null;
  const key = event.key.toLowerCase();
  if (key === "z") return { type: event.shiftKey ? "redo" : "undo" };
  if (key === "y" && !event.shiftKey) return { type: "redo" };
  return null;
}

/** What Annotating places on a page: a text, a Stroke with the Pen, or
 * nothing, with the Eraser. */
export type AnnotationKind = "text" | "pen" | "eraser";

const KINDS = new Map<string, AnnotationKind>([
  ["t", "text"],
  ["p", "pen"],
  ["e", "eraser"],
]);

/** The Annotation kind a key picks while Annotating: T, P or E. */
export function kindShortcut(event: Keys): AnnotationKind | null {
  if (combined(event) || event.shiftKey || event.repeat) return null;
  return KINDS.get(event.key.toLowerCase()) ?? null;
}

/** A stable name for a command, to find its button. */
export function commandKey(command: Command): string {
  return command.type === "nudge" ? `nudge${command.delta}` : command.type;
}

/** Whether the focused element needs `key` itself, such as a text field,
 * a list, or a slider moved with the arrows. */
export function ownsKey(target: EventTarget | null, key: string): boolean {
  if (!(target instanceof HTMLElement)) return false;
  if (target.isContentEditable || target instanceof HTMLTextAreaElement) {
    return true;
  }
  if (target instanceof HTMLSelectElement) return true;
  if (target instanceof HTMLInputElement) {
    return target.type !== "range" || ARROWS.has(key);
  }
  return false;
}

/** Whether a dialog or a menu holds the window. */
export function held(): boolean {
  return document.querySelector('[aria-modal="true"], [role="menu"]') !== null;
}

/** Whether a key press types text: a character, Shift or AltGr allowed
 * (Windows sends AltGr as Ctrl and Alt), or a dead key that starts one.
 * Space is not: it clicks the focused button. */
export function typesText(event: Keys): boolean {
  if (event.metaKey || event.ctrlKey !== event.altKey) return false;
  if (event.key === "Dead") return true;
  return [...event.key].length === 1 && event.key !== " ";
}

/** What a History shortcut does: Back or Forward. */
export type WalkCommand = { type: "back" | "forward" };

const WALK_KEYS = new Map<string, WalkCommand["type"]>([
  ["ArrowLeft", "back"],
  ["ArrowRight", "forward"],
]);

/** The History command of a key press, if it is a shortcut: Alt and an
 * arrow, as in a web browser, or a keyboard's own Back and Forward keys. */
export function walkShortcut(event: Keys): WalkCommand | null {
  if (event.key === "BrowserBack") return { type: "back" };
  if (event.key === "BrowserForward") return { type: "forward" };
  if (!event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) {
    return null;
  }
  const type = WALK_KEYS.get(event.key);
  return type ? { type } : null;
}

/** The History command of a mouse button, if it is the back (3) or the
 * forward (4) side button. */
export function walkButton(button: number): WalkCommand | null {
  if (button === 3) return { type: "back" };
  if (button === 4) return { type: "forward" };
  return null;
}

/** Whether a key press puts the window in full screen or out of it: F11
 * alone, not held. */
export function fullscreenShortcut(event: Keys): boolean {
  if (combined(event) || event.shiftKey || event.repeat) return false;
  return event.key === "F11";
}
