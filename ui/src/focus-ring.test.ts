// The focus ring shows only where the keyboard moved the focus.
import { fireEvent } from "@testing-library/svelte";
import { afterEach, beforeEach, expect, test } from "vitest";
import { trackFocusRing } from "./focus-ring";

let stop = () => {};
let first: HTMLButtonElement;
let second: HTMLButtonElement;

beforeEach(() => {
  document.body.innerHTML = "<button>First</button><button>Second</button>";
  [first, second] = [...document.querySelectorAll("button")];
  stop = trackFocusRing(document);
});

afterEach(() => {
  stop();
  delete document.documentElement.dataset.focusRing;
});

const ringed = () => "focusRing" in document.documentElement.dataset;

test("a focus moved by the keyboard shows the ring", () => {
  fireEvent.keyDown(document.body, { key: "Tab" });
  second.focus();
  expect(ringed()).toBe(true);
});

test("a key that moves no focus shows no ring on a clicked element", () => {
  fireEvent.pointerDown(first);
  first.focus();
  fireEvent.keyDown(first, { key: "F11" });
  expect(ringed()).toBe(false);
});

test("a click hides the ring", () => {
  fireEvent.keyDown(document.body, { key: "Tab" });
  second.focus();
  fireEvent.pointerDown(first);
  expect(ringed()).toBe(false);
});

test("a focus moved by a script after a click shows no ring", () => {
  fireEvent.keyDown(document.body, { key: "Tab" });
  fireEvent.pointerDown(document.body);
  second.focus();
  expect(ringed()).toBe(false);
});

test("a combination with Ctrl, Alt or the Windows key is no keyboard focus", () => {
  for (const modifier of ["ctrlKey", "altKey", "metaKey"]) {
    fireEvent.pointerDown(document.body);
    first.blur();
    second.blur();
    fireEvent.keyDown(document.body, { key: "Tab", [modifier]: true });
    second.focus();
    expect(ringed()).toBe(false);
  }
});

test("once stopped, the ring no longer follows", () => {
  stop();
  fireEvent.keyDown(document.body, { key: "Tab" });
  second.focus();
  expect(ringed()).toBe(false);
});
