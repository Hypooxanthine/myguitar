import { describe, expect, test } from "vitest";
import { commandKey, ownsKey, pageShortcut, shortcut } from "./shortcuts";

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
