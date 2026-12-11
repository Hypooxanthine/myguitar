import { describe, expect, test } from "vitest";
import {
  autoscrollShortcut,
  commandKey,
  fullscreenShortcut,
  ownsKey,
  pageShortcut,
  shortcut,
  typesText,
  walkButton,
  walkShortcut,
  zoomShortcut,
  editShortcut,
  kindShortcut,
} from "./shortcuts";

function keys(key: string, modifiers: Partial<KeyboardEvent> = {}) {
  return {
    key,
    shiftKey: false,
    ctrlKey: false,
    altKey: false,
    metaKey: false,
    repeat: false,
    ...modifiers,
  };
}

function press(key: string, modifiers: Partial<KeyboardEvent> = {}) {
  return shortcut(keys(key, modifiers));
}

describe("shortcut", () => {
  test.each([
    ["ArrowUp", false, 1],
    ["ArrowRight", false, 1],
    ["ArrowDown", false, -1],
    ["ArrowLeft", false, -1],
    ["ArrowUp", true, 5],
    ["ArrowRight", true, 5],
    ["ArrowDown", true, -5],
    ["ArrowLeft", true, -5],
  ])("%s with Shift %s nudges by %i", (key, shiftKey, delta) => {
    expect(press(key, { shiftKey })).toEqual({ type: "nudge", delta });
  });

  test("arrows repeat while held", () => {
    expect(press("ArrowUp", { repeat: true })).toEqual({
      type: "nudge",
      delta: 1,
    });
  });

  test("Space toggles and T taps, once per press", () => {
    expect(press(" ")).toEqual({ type: "toggle" });
    expect(press("t")).toEqual({ type: "tap" });
    expect(press("T")).toEqual({ type: "tap" });
    expect(press(" ", { repeat: true })).toBeNull();
    expect(press("t", { repeat: true })).toBeNull();
  });

  test("other keys and combinations are not shortcuts", () => {
    expect(press("a")).toBeNull();
    expect(press("Enter")).toBeNull();
    expect(press("T", { shiftKey: true })).toBeNull();
    expect(press("ArrowUp", { ctrlKey: true })).toBeNull();
    expect(press(" ", { altKey: true })).toBeNull();
    expect(press("t", { metaKey: true })).toBeNull();
  });
});

describe("pageShortcut", () => {
  test.each([
    ["ArrowLeft", "previousPage"],
    ["PageUp", "previousPage"],
    ["ArrowRight", "nextPage"],
    ["PageDown", "nextPage"],
    ["Home", "firstPage"],
    ["End", "lastPage"],
  ])("%s turns to the %s", (key, type) => {
    expect(pageShortcut(keys(key))).toEqual({ type });
    expect(pageShortcut(keys(key, { repeat: true }))).toEqual({ type });
  });

  test("other keys and combinations do not turn pages", () => {
    expect(pageShortcut(keys("ArrowUp"))).toBeNull();
    expect(pageShortcut(keys(" "))).toBeNull();
    expect(pageShortcut(keys("ArrowRight", { ctrlKey: true }))).toBeNull();
    expect(pageShortcut(keys("Home", { altKey: true }))).toBeNull();
    expect(pageShortcut(keys("End", { metaKey: true }))).toBeNull();
    expect(pageShortcut(keys("PageDown", { shiftKey: true }))).toBeNull();
  });
});

test("each command has its own key", () => {
  const keys = [
    commandKey({ type: "nudge", delta: 1 }),
    commandKey({ type: "nudge", delta: -1 }),
    commandKey({ type: "nudge", delta: 5 }),
    commandKey({ type: "tap" }),
    commandKey({ type: "toggle" }),
  ];
  expect(new Set(keys).size).toBe(keys.length);
});

describe("ownsKey", () => {
  function element(html: string): Element {
    const host = document.createElement("div");
    host.innerHTML = html;
    return host.firstElementChild!;
  }

  test("text fields and lists keep every key", () => {
    for (const html of [
      '<input type="text">',
      "<textarea></textarea>",
      "<select></select>",
    ]) {
      expect(ownsKey(element(html), " "), html).toBe(true);
      expect(ownsKey(element(html), "ArrowUp"), html).toBe(true);
    }
  });

  test("sliders keep only the arrows", () => {
    const slider = element('<input type="range">');
    expect(ownsKey(slider, "ArrowLeft")).toBe(true);
    expect(ownsKey(slider, " ")).toBe(false);
  });

  test("buttons and the page leave keys to shortcuts", () => {
    expect(ownsKey(element("<button></button>"), " ")).toBe(false);
    expect(ownsKey(document.body, "ArrowUp")).toBe(false);
    expect(ownsKey(null, " ")).toBe(false);
    expect(ownsKey(window, " ")).toBe(false);
  });
});

describe("zoomShortcut", () => {
  const ctrl = (key: string, code = "", more: Partial<KeyboardEvent> = {}) =>
    zoomShortcut({ ...keys(key, { ctrlKey: true, ...more }), code });

  test.each([
    ["+", "Equal", "zoomIn"],
    ["=", "Equal", "zoomIn"],
    ["+", "NumpadAdd", "zoomIn"],
    ["-", "Minus", "zoomOut"],
    ["-", "NumpadSubtract", "zoomOut"],
  ])("Ctrl+%s (%s) gives %s", (key, code, type) => {
    expect(ctrl(key, code)).toEqual({ type });
    expect(ctrl(key, code, { shiftKey: true })).toEqual({ type });
  });

  test("Ctrl+0 goes back to the whole page, whatever the layout", () => {
    const whole = { type: "setZoom", zoom: "wholePage" };
    expect(ctrl("0", "Digit0")).toEqual(whole);
    expect(ctrl("à", "Digit0")).toEqual(whole);
    expect(ctrl("0", "Numpad0")).toEqual(whole);
  });

  test("other keys and combinations do not zoom", () => {
    expect(zoomShortcut({ ...keys("+"), code: "Equal" })).toBeNull();
    expect(ctrl("+", "Equal", { altKey: true })).toBeNull();
    expect(ctrl("-", "Minus", { metaKey: true })).toBeNull();
    expect(ctrl("1", "Digit1")).toBeNull();
  });
});

describe("walkShortcut", () => {
  test.each([
    ["ArrowLeft", { altKey: true }, "back"],
    ["ArrowRight", { altKey: true }, "forward"],
    ["BrowserBack", {}, "back"],
    ["BrowserForward", {}, "forward"],
  ])("%s with %o walks %s", (key, modifiers, type) => {
    expect(walkShortcut(keys(key, modifiers))).toEqual({ type });
  });

  test.each([
    ["ArrowLeft", {}],
    ["ArrowUp", { altKey: true }],
    ["ArrowLeft", { altKey: true, ctrlKey: true }],
    ["ArrowLeft", { altKey: true, shiftKey: true }],
    ["ArrowRight", { altKey: true, metaKey: true }],
  ])("%s with %o is no shortcut", (key, modifiers) => {
    expect(walkShortcut(keys(key, modifiers))).toBeNull();
  });
});

describe("walkButton", () => {
  test("the side buttons walk back and forward", () => {
    expect(walkButton(3)).toEqual({ type: "back" });
    expect(walkButton(4)).toEqual({ type: "forward" });
  });

  test("the other buttons do not walk", () => {
    for (const button of [0, 1, 2]) expect(walkButton(button)).toBeNull();
  });
});

describe("fullscreenShortcut", () => {
  test("F11 alone toggles full screen", () => {
    expect(fullscreenShortcut(keys("F11"))).toBe(true);
  });

  test("other keys, combinations and held F11 do not", () => {
    expect(fullscreenShortcut(keys("F10"))).toBe(false);
    for (const modifier of [
      "shiftKey",
      "ctrlKey",
      "altKey",
      "metaKey",
      "repeat",
    ]) {
      expect(fullscreenShortcut(keys("F11", { [modifier]: true }))).toBe(false);
    }
  });
});

describe("typesText", () => {
  test.each([
    ["a", {}],
    ["A", { shiftKey: true }],
    ["7", {}],
    ["é", {}],
    ["?", { shiftKey: true }],
    // AltGr, as Windows sends it: Ctrl and Alt together.
    ["@", { ctrlKey: true, altKey: true }],
    // A dead key, such as ^ before e on a French layout.
    ["Dead", {}],
  ])("%s with %o types text", (key, modifiers) => {
    expect(typesText(keys(key, modifiers))).toBe(true);
  });

  test.each([
    // Space clicks the focused button.
    [" ", {}],
    ["Backspace", {}],
    ["Delete", {}],
    ["Enter", {}],
    ["ArrowDown", {}],
    ["F2", {}],
    ["a", { ctrlKey: true }],
    ["a", { altKey: true }],
    ["a", { metaKey: true }],
    ["@", { ctrlKey: true, altKey: true, metaKey: true }],
  ])("%s with %o types no text", (key, modifiers) => {
    expect(typesText(keys(key, modifiers))).toBe(false);
  });
});

describe("autoscrollShortcut", () => {
  test("Space alone starts and stops the Autoscroll", () => {
    expect(autoscrollShortcut(keys(" "))).toBe(true);
    expect(autoscrollShortcut(keys(" ", { repeat: true }))).toBe(true);
  });

  test.each([
    { shiftKey: true },
    { ctrlKey: true },
    { altKey: true },
    { metaKey: true },
  ])("Space with %o does not", (modifiers) => {
    expect(autoscrollShortcut(keys(" ", modifiers))).toBe(false);
  });

  test("another key does not", () => {
    expect(autoscrollShortcut(keys("a"))).toBe(false);
  });
});

describe("kindShortcut", () => {
  test("T, P and E pick the text, the Pen and the Eraser", () => {
    expect(kindShortcut(keys("t"))).toBe("text");
    expect(kindShortcut(keys("P"))).toBe("pen");
    expect(kindShortcut(keys("e"))).toBe("eraser");
  });

  test("other keys, combinations and repeats pick nothing", () => {
    expect(kindShortcut(keys("a"))).toBeNull();
    expect(kindShortcut(keys("p", { ctrlKey: true }))).toBeNull();
    expect(kindShortcut(keys("P", { shiftKey: true }))).toBeNull();
    expect(kindShortcut(keys("e", { repeat: true }))).toBeNull();
  });
});

describe("editShortcut", () => {
  const edit = (key: string, modifiers: Partial<KeyboardEvent> = {}) =>
    editShortcut(keys(key, { ctrlKey: true, ...modifiers }));

  test("Ctrl+Z undoes, Ctrl+Y and Ctrl+Shift+Z redo", () => {
    expect(edit("z")).toEqual({ type: "undo" });
    expect(edit("Z", { shiftKey: true })).toEqual({ type: "redo" });
    expect(edit("y")).toEqual({ type: "redo" });
    expect(edit("Y", { capsLock: true } as Partial<KeyboardEvent>)).toEqual({
      type: "redo",
    });
  });

  test("other keys and combinations are not", () => {
    expect(edit("y", { shiftKey: true })).toBeNull();
    expect(edit("z", { altKey: true })).toBeNull();
    expect(edit("z", { metaKey: true })).toBeNull();
    expect(edit("w")).toBeNull();
    expect(editShortcut(keys("z"))).toBeNull();
  });
});
