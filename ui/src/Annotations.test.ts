// Drives the Annotations of the viewer as a user would: by accessible
// names, clicks, drags and keys.
import { fireEvent, render, screen, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { flushSync } from "svelte";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import Viewer from "./Viewer.svelte";
import type { OpenScoreView, StrokeView, TextView } from "./backend";
import { chosen } from "./annotation-kind";
import { openScoreView } from "./testing";

/** Stands for the browser's ResizeObserver: `resize` sets the size of
 * every observed element, in CSS pixels. */
class FakeResizeObserver {
  static all = new Set<FakeResizeObserver>();
  constructor(private callback: ResizeObserverCallback) {
    FakeResizeObserver.all.add(this);
  }
  observe() {}
  disconnect() {
    FakeResizeObserver.all.delete(this);
  }
}

function resize(width: number, height: number) {
  for (const observer of FakeResizeObserver.all) {
    const entry = { contentRect: { width, height } } as ResizeObserverEntry;
    observer["callback"]([entry], observer as unknown as ResizeObserver);
  }
  flushSync();
}

beforeEach(() => {
  chosen.kind = "text";
  chosen.color = "blue";
  chosen.thickness = "medium";
  vi.stubGlobal("ResizeObserver", FakeResizeObserver);
  vi.stubGlobal("devicePixelRatio", 1);
});

afterEach(() => {
  vi.unstubAllGlobals();
  FakeResizeObserver.all.clear();
});

function note(changes: Partial<TextView> = {}): TextView {
  return {
    id: 4,
    page: 1,
    place: { x: 0.25, y: 0.5 },
    kind: "text",
    text: "palm mute",
    ...changes,
  };
}

/** Layla laid out Vertical in a 400 × 600 area: page 1 is 400 × 600 CSS
 * pixels, 300 down; page 2 is 916 down. */
function setup(changes: Partial<OpenScoreView> = {}) {
  const act = vi.fn();
  const user = userEvent.setup();
  const score = (more: Partial<OpenScoreView> = {}) =>
    openScoreView({ scrolling: "vertical", page: 1, ...changes, ...more });
  const result = render(Viewer, { view: { score: score() }, act });
  const show = (more: Partial<OpenScoreView>) =>
    result.rerender({ view: { score: score(more) }, act });
  resize(400, 600);
  return { act, user, show, ...result };
}

const button = (name: string) => screen.getByRole("button", { name });
const annotate = () => button("Annotate");

/** The layer of `page` that catches clicks while Annotating, placed where
 * the page is seen. */
function layer(container: HTMLElement, page = 1): HTMLElement {
  const layers = container.querySelectorAll<HTMLElement>(".layer");
  const found = layers[page - 1];
  const top = parseFloat(found.style.top);
  found.getBoundingClientRect = () =>
    ({ left: 0, top, width: 400, height: 600 }) as DOMRect;
  return found;
}

test("annotations show at their place, their text growing with the page", () => {
  const { container } = setup({ annotations: [note()] });
  const shown = screen.getByRole("note", {
    name: "Annotation on page 1: palm mute",
  });
  expect(shown).toHaveTextContent("palm mute");
  const spot = shown.parentElement!;
  // 400 × 600 pixels, 300 down: a quarter across, half down.
  expect(spot).toHaveStyle({ left: "100px", top: "600px", fontSize: "8px" });
  // Outside Annotating, they cannot change and no click is caught.
  expect(container.querySelector(".layer")).toBeNull();
  expect(
    screen.queryByRole("button", { name: /palm mute/ }),
  ).not.toBeInTheDocument();
});

test("while Annotating, a click on a page writes a new annotation there", async () => {
  const { act, user, container } = setup();
  expect(annotate()).toHaveAttribute("aria-pressed", "false");
  await user.click(annotate());
  expect(annotate()).toHaveAttribute("aria-pressed", "true");
  await fireEvent.click(layer(container, 2), {
    clientX: 100,
    clientY: 916 + 150,
  });
  const field = screen.getByRole("textbox", {
    name: "New annotation on page 2",
  });
  expect(field).toHaveFocus();
  expect(field.parentElement).toHaveStyle({ left: "100px", top: "1066px" });
  await user.type(field, "let{Enter}ring");
  expect(act).not.toHaveBeenCalled();
  await user.keyboard("{Escape}");
  expect(act).toHaveBeenCalledWith({
    type: "addAnnotation",
    page: 2,
    place: { x: 0.25, y: 0.25 },
    text: "let\nring",
  });
  expect(screen.queryByRole("textbox")).not.toBeInTheDocument();
});

test("a click on a page that ends a writing starts no other", async () => {
  const { act, user, container } = setup();
  await user.click(annotate());
  await fireEvent.click(layer(container), { clientX: 10, clientY: 310 });
  await user.type(screen.getByRole("textbox"), "slide");
  await user.click(layer(container, 2));
  expect(act).toHaveBeenCalledTimes(1);
  expect(screen.queryByRole("textbox")).not.toBeInTheDocument();
  // The next click starts one.
  await user.click(layer(container, 2));
  expect(screen.getByRole("textbox")).toHaveFocus();
});

test("a new annotation left empty is not placed", async () => {
  const { act, user, container } = setup();
  await user.click(annotate());
  await fireEvent.click(layer(container), { clientX: 10, clientY: 310 });
  await user.type(screen.getByRole("textbox"), "   ");
  // A click elsewhere ends the writing too.
  await user.click(annotate());
  expect(act).not.toHaveBeenCalled();
});

test("a click on an annotation edits it; emptied, it is removed", async () => {
  const { act, user } = setup({ annotations: [note()] });
  await user.click(annotate());
  await user.click(button("Annotation on page 1: palm mute"));
  const field = screen.getByRole("textbox", { name: "Annotation on page 1" });
  expect(field).toHaveValue("palm mute");
  expect(field).toHaveFocus();
  // Unchanged, it sends nothing.
  await user.keyboard("{Escape}");
  expect(act).not.toHaveBeenCalled();
  await user.click(button("Annotation on page 1: palm mute"));
  await user.clear(screen.getByRole("textbox"));
  await user.type(screen.getByRole("textbox"), "slide");
  await user.keyboard("{Escape}");
  expect(act).toHaveBeenLastCalledWith({
    type: "setAnnotationText",
    id: 4,
    text: "slide",
  });
  await user.click(button("Annotation on page 1: palm mute"));
  await user.clear(screen.getByRole("textbox"));
  await user.keyboard("{Escape}");
  expect(act).toHaveBeenLastCalledWith({
    type: "setAnnotationText",
    id: 4,
    text: "",
  });
});

test("dragging an annotation moves it within its page", async () => {
  const { act, user } = setup({ annotations: [note()] });
  await user.click(annotate());
  const shown = button("Annotation on page 1: palm mute");
  await fireEvent.mouseDown(shown, { button: 0, clientX: 100, clientY: 600 });
  await fireEvent.mouseMove(window, { clientX: 140, clientY: 660 });
  expect(shown.parentElement).toHaveStyle({ left: "140px", top: "660px" });
  // Past the edge of the page, it stops at the edge.
  await fireEvent.mouseMove(window, { clientX: 900, clientY: 660 });
  await fireEvent.mouseUp(window, { button: 0 });
  expect(act).toHaveBeenCalledWith({
    type: "moveAnnotation",
    id: 4,
    place: { x: 1, y: 0.6 },
  });
  expect(screen.queryByRole("textbox")).not.toBeInTheDocument();
  // A drag back where it was sends nothing.
  act.mockClear();
  await fireEvent.mouseDown(shown, { button: 0, clientX: 100, clientY: 600 });
  await fireEvent.mouseMove(window, { clientX: 140, clientY: 600 });
  await fireEvent.mouseMove(window, { clientX: 100, clientY: 600 });
  await fireEvent.mouseUp(window, { button: 0 });
  expect(act).not.toHaveBeenCalled();
  // Other buttons do not drag.
  await fireEvent.mouseDown(shown, { button: 2, clientX: 100, clientY: 600 });
  await fireEvent.mouseMove(window, { clientX: 140, clientY: 600 });
  await fireEvent.mouseUp(window, { button: 2 });
  expect(act).not.toHaveBeenCalled();
});

test("the keyboard edits, moves and removes an annotation", async () => {
  const { act, user } = setup({
    annotations: [note({ place: { x: 0, y: 0.5 } })],
  });
  await user.click(annotate());
  button("Annotation on page 1: palm mute").focus();
  await user.keyboard("{ArrowRight}");
  expect(act).toHaveBeenLastCalledWith({
    type: "moveAnnotation",
    id: 4,
    place: { x: 0.01, y: 0.5 },
  });
  await user.keyboard("{Shift>}{ArrowDown}{/Shift}");
  expect(act).toHaveBeenLastCalledWith({
    type: "moveAnnotation",
    id: 4,
    place: { x: 0, y: 0.55 },
  });
  await user.keyboard("{ArrowUp}");
  expect(act).toHaveBeenLastCalledWith({
    type: "moveAnnotation",
    id: 4,
    place: { x: 0, y: 0.49 },
  });
  // Already at the left edge: nothing to send.
  act.mockClear();
  await user.keyboard("{ArrowLeft}{Control>}{ArrowRight}{/Control}");
  expect(act).not.toHaveBeenCalled();
  await user.keyboard("{Delete}");
  expect(act).toHaveBeenLastCalledWith({ type: "removeAnnotation", id: 4 });
  await user.keyboard("{Enter}");
  expect(
    screen.getByRole("textbox", { name: "Annotation on page 1" }),
  ).toHaveFocus();
});

test("the remove button removes an annotation", async () => {
  const { act, user } = setup({ annotations: [note()] });
  await user.click(annotate());
  await user.click(button("Remove annotation on page 1: palm mute"));
  expect(act).toHaveBeenCalledWith({ type: "removeAnnotation", id: 4 });
});

test("annotations that cannot be read are told, and cannot change", () => {
  setup({ annotationsProblem: "The annotations cannot be shown: damaged." });
  expect(screen.getByRole("alert")).toHaveTextContent(
    "The annotations cannot be shown: damaged.",
  );
  expect(annotate()).toBeDisabled();
  expect(button("Hide annotations")).toBeDisabled();
  expect(annotate()).toHaveAttribute(
    "title",
    "The annotations cannot be shown: damaged.",
  );
});

test("Annotating and the Autoscroll stop each other", async () => {
  const { user } = setup();
  const autoscroll = button("Autoscroll");
  await user.click(autoscroll);
  expect(autoscroll).toHaveAttribute("aria-pressed", "true");
  await user.click(annotate());
  expect(autoscroll).toHaveAttribute("aria-pressed", "false");
  await user.click(autoscroll);
  expect(annotate()).toHaveAttribute("aria-pressed", "false");
});

test("another score ends Annotating, and what was being written", async () => {
  const { user, show, container } = setup();
  await user.click(annotate());
  await fireEvent.click(layer(container), { clientX: 10, clientY: 310 });
  await show({ id: 2, title: "Tears" });
  expect(annotate()).toHaveAttribute("aria-pressed", "false");
  expect(screen.queryByRole("textbox")).not.toBeInTheDocument();
  expect(container.querySelector(".layer")).toBeNull();
});

test("while Annotating, a click on a Link writes there instead", async () => {
  const link = {
    page: 1,
    area: { left: 0, top: 0, right: 1, bottom: 1 },
    to: { page: 3, x: null, y: null },
  };
  const { act, user, container } = setup({ links: [link] });
  await user.click(annotate());
  await fireEvent.click(layer(container), { clientX: 10, clientY: 310 });
  expect(screen.getByRole("textbox")).toBeInTheDocument();
  expect(act).not.toHaveBeenCalled();
});

test("the annotations can be hidden, which ends Annotating", async () => {
  const { act, user, show, container } = setup({ annotations: [note()] });
  const hide = button("Hide annotations");
  expect(hide).toHaveAttribute("aria-pressed", "false");
  await user.click(annotate());
  await user.click(hide);
  expect(act).toHaveBeenCalledWith({
    type: "setAnnotationsHidden",
    hidden: true,
  });
  expect(annotate()).toHaveAttribute("aria-pressed", "false");
  await show({ annotations: [note()], annotationsHidden: true });
  expect(hide).toHaveAttribute("aria-pressed", "true");
  expect(screen.queryByRole("note")).not.toBeInTheDocument();
  await user.click(hide);
  expect(act).toHaveBeenLastCalledWith({
    type: "setAnnotationsHidden",
    hidden: false,
  });
  expect(container.querySelector(".layer")).toBeNull();
});

test("Annotating shows the hidden annotations", async () => {
  const { act, user, show } = setup({ annotationsHidden: true });
  await user.click(annotate());
  expect(act).toHaveBeenCalledWith({
    type: "setAnnotationsHidden",
    hidden: false,
  });
  // Shown already: nothing to send.
  await show({ annotationsHidden: false });
  act.mockClear();
  await user.click(annotate());
  await user.click(annotate());
  expect(act).not.toHaveBeenCalled();
});

test("while Annotating, Undo and Redo take back and do again", async () => {
  const { act, user, show } = setup({ annotations: [note()] });
  expect(
    screen.queryByRole("button", { name: "Undo" }),
  ).not.toBeInTheDocument();
  // Outside Annotating, the keys do nothing.
  await user.keyboard("{Control>}z{/Control}");
  expect(act).not.toHaveBeenCalled();
  await user.click(annotate());
  expect(button("Undo")).toBeDisabled();
  expect(button("Redo")).toBeDisabled();
  // Nothing to undo: nothing sent.
  await user.keyboard("{Control>}z{/Control}");
  expect(act).not.toHaveBeenCalled();
  await show({ annotations: [note()], canUndo: true, canRedo: true });
  await user.click(button("Undo"));
  expect(act).toHaveBeenLastCalledWith({ type: "undo" });
  await user.click(button("Redo"));
  expect(act).toHaveBeenLastCalledWith({ type: "redo" });
  act.mockClear();
  await user.keyboard("{Control>}z{/Control}");
  await user.keyboard("{Control>}y{/Control}");
  await user.keyboard("{Control>}{Shift>}Z{/Shift}{/Control}");
  expect(act.mock.calls).toEqual([
    [{ type: "undo" }],
    [{ type: "redo" }],
    [{ type: "redo" }],
  ]);
});

test("while a text is typed, Ctrl+Z is the field's own", async () => {
  const { act, user, show } = setup({ canUndo: true });
  await user.click(annotate());
  await show({ canUndo: true });
  await user.click(button("Undo"));
  act.mockClear();
  const region = screen.getByRole("region", { name: "Page" });
  const layer = region.querySelector<HTMLElement>(".layer")!;
  layer.getBoundingClientRect = () =>
    ({ left: 0, top: 300, width: 400, height: 600 }) as DOMRect;
  await fireEvent.click(layer, { clientX: 10, clientY: 310 });
  await user.type(screen.getByRole("textbox"), "ab");
  await user.keyboard("{Control>}z{/Control}");
  expect(act).not.toHaveBeenCalled();
});

function line(changes: Partial<StrokeView> = {}): StrokeView {
  return {
    id: 7,
    page: 1,
    place: { x: 0.25, y: 0.5 },
    kind: "stroke",
    points: [
      { x: 0.5, y: 0.5 },
      { x: 0.5, y: 0.75 },
    ],
    color: "blue",
    thickness: "medium",
    ...changes,
  };
}

/** Stands for the WebView's hit testing, which jsdom lacks: the elements
 * under a point of the window. */
function hitTest(under: (x: number, y: number) => Element[]) {
  document.elementsFromPoint = under;
}

afterEach(() => {
  delete (document as Partial<Document>).elementsFromPoint;
});

/** Picks an Annotation kind with its button. */
const kind = (name: string) =>
  within(screen.getByRole("group", { name: "Annotation kind" })).getByRole(
    "button",
    { name },
  );

/** Presses, moves through `points` and releases the pointer on `target`,
 * in CSS pixels of the window. */
async function stroke(target: HTMLElement, points: [number, number][]) {
  const [[x, y], ...rest] = points;
  const at = (clientX: number, clientY: number) => ({
    pointerId: 1,
    button: 0,
    clientX,
    clientY,
  });
  await fireEvent.pointerDown(target, at(x, y));
  for (const [x, y] of rest) await fireEvent.pointerMove(target, at(x, y));
  await fireEvent.pointerUp(target, at(...points[points.length - 1]));
}

test("while Annotating, the text, the Pen or the Eraser is chosen", async () => {
  const { user, unmount } = setup();
  expect(
    screen.queryByRole("group", { name: "Annotation kind" }),
  ).not.toBeInTheDocument();
  await user.click(annotate());
  expect(kind("Text")).toHaveAttribute("aria-pressed", "true");
  await user.click(kind("Pen"));
  expect(kind("Pen")).toHaveAttribute("aria-pressed", "true");
  expect(kind("Text")).toHaveAttribute("aria-pressed", "false");
  await user.keyboard("e");
  expect(kind("Eraser")).toHaveAttribute("aria-pressed", "true");
  await user.keyboard("t");
  expect(kind("Text")).toHaveAttribute("aria-pressed", "true");
  await user.keyboard("p");
  // Kept until myguitar closes, even once the Viewer is gone.
  unmount();
  setup();
  await user.click(annotate());
  expect(kind("Pen")).toHaveAttribute("aria-pressed", "true");
});

test("outside Annotating, or while a text is typed, T, P and E pick nothing", async () => {
  const { user, container } = setup();
  await user.keyboard("p");
  await user.click(annotate());
  expect(kind("Text")).toHaveAttribute("aria-pressed", "true");
  await fireEvent.click(layer(container), { clientX: 10, clientY: 310 });
  await user.type(screen.getByRole("textbox"), "pe");
  expect(screen.getByRole("textbox")).toHaveValue("pe");
  expect(kind("Text")).toHaveAttribute("aria-pressed", "true");
});

test("strokes show on their page, and grow with it", () => {
  setup({ annotations: [line()] });
  const shown = screen.getByRole("img", { name: "Stroke on page 1" });
  // 400 × 600 pixels: from a quarter across, half down.
  expect(shown).toHaveAttribute("d", "M 100 300 Q 200 300 200 375 L 200 450");
  expect(shown.closest("svg")).toHaveStyle({ left: "0px", top: "300px" });
  expect(shown).toHaveAttribute("stroke-width", "1.2");
  expect(shown).toHaveAttribute("stroke", "#1d4ed8");
});

test("each stroke shows in its Color and Thickness", async () => {
  const { user } = setup({
    annotations: [
      line({ id: 1, color: "red", thickness: "thick" }),
      line({ id: 2, color: "black", thickness: "fine" }),
    ],
  });
  const [thick, fine] = screen.getAllByRole("img", {
    name: "Stroke on page 1",
  });
  // A share of the page's width: 400 pixels here, never under a pixel.
  expect(thick).toHaveAttribute("stroke-width", "2.4");
  expect(thick).toHaveAttribute("stroke", "#dc2626");
  expect(fine).toHaveAttribute("stroke-width", "1");
  expect(fine).toHaveAttribute("stroke", "#111827");
  // The Eraser finds each a little wider than it is drawn.
  await user.click(annotate());
  const hits = document.querySelectorAll(".hit");
  expect(hits[0]).toHaveAttribute("stroke-width", "14.4");
  expect(hits[1]).toHaveAttribute("stroke-width", "13");
});

/** Picks a Color or a Thickness of the Pen with its button. */
const pen = (group: "Pen color" | "Pen thickness", name: string) =>
  within(screen.getByRole("group", { name: group })).getByRole("button", {
    name,
  });

test("with the Pen, a Color and a Thickness are chosen, kept until myguitar closes", async () => {
  const { act, user, container, unmount } = setup();
  await user.click(annotate());
  expect(
    screen.queryByRole("group", { name: "Pen color" }),
  ).not.toBeInTheDocument();
  await user.click(kind("Pen"));
  expect(pen("Pen color", "Blue")).toHaveAttribute("aria-pressed", "true");
  expect(pen("Pen thickness", "Medium")).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  for (const name of ["Red", "Green", "Orange", "Purple", "Black"])
    expect(pen("Pen color", name)).toHaveAttribute("aria-pressed", "false");
  await user.click(pen("Pen color", "Red"));
  await user.click(pen("Pen thickness", "Thick"));
  expect(pen("Pen color", "Red")).toHaveAttribute("aria-pressed", "true");
  expect(pen("Pen color", "Blue")).toHaveAttribute("aria-pressed", "false");
  expect(pen("Pen thickness", "Fine")).toHaveAttribute("aria-pressed", "false");
  // Shown in them while drawn, and drawn in them.
  await fireEvent.pointerDown(layer(container), {
    pointerId: 1,
    button: 0,
    clientX: 100,
    clientY: 450,
  });
  const drawn = container.querySelectorAll(".strokes")[0].querySelector("path");
  expect(drawn).toHaveAttribute("stroke", "#dc2626");
  expect(drawn).toHaveAttribute("stroke-width", "2.4");
  await fireEvent.pointerUp(layer(container), { pointerId: 1, button: 0 });
  expect(act).toHaveBeenCalledWith({
    type: "addStroke",
    page: 1,
    place: { x: 0.25, y: 0.25 },
    points: [],
    color: "red",
    thickness: "thick",
  });
  // Choosing them is no step to undo.
  expect(act).toHaveBeenCalledTimes(1);
  // Only the Pen shows them.
  await user.keyboard("e");
  expect(
    screen.queryByRole("group", { name: "Pen thickness" }),
  ).not.toBeInTheDocument();
  unmount();
  setup();
  await user.click(annotate());
  await user.keyboard("p");
  expect(pen("Pen color", "Red")).toHaveAttribute("aria-pressed", "true");
  expect(pen("Pen thickness", "Thick")).toHaveAttribute("aria-pressed", "true");
});

test("the Pen draws a stroke from press to release", async () => {
  const { act, user, container } = setup();
  await user.click(annotate());
  await user.click(kind("Pen"));
  const pen = layer(container, 2);
  await fireEvent.pointerDown(pen, {
    pointerId: 1,
    button: 0,
    clientX: 100,
    clientY: 916 + 150,
  });
  await fireEvent.pointerMove(pen, {
    pointerId: 1,
    clientX: 200,
    clientY: 916 + 150,
  });
  // Another pointer draws nothing on it.
  await fireEvent.pointerMove(pen, { pointerId: 2, clientX: 0, clientY: 0 });
  // Shown while drawn.
  const drawn = container.querySelectorAll(".strokes")[1];
  expect(drawn.querySelector("path")).toHaveAttribute(
    "d",
    "M 100 150 L 200 150",
  );
  await fireEvent.pointerUp(pen, { pointerId: 1, button: 0 });
  expect(act).toHaveBeenCalledWith({
    type: "addStroke",
    page: 2,
    place: { x: 0.25, y: 0.25 },
    points: [{ x: 0.5, y: 0.25 }],
    color: "blue",
    thickness: "medium",
  });
  expect(drawn.querySelector("path")).toBeNull();
});

test("a press of the Pen without moving draws a dot", async () => {
  const { act, user, container } = setup();
  await user.click(annotate());
  await user.click(kind("Pen"));
  await stroke(layer(container), [
    [100, 450],
    [100, 450],
  ]);
  expect(act).toHaveBeenCalledWith({
    type: "addStroke",
    page: 1,
    place: { x: 0.25, y: 0.25 },
    points: [],
    color: "blue",
    thickness: "medium",
  });
});

test("a stroke that leaves its page stops at the edge", async () => {
  const { act, user, container } = setup();
  await user.click(annotate());
  await user.click(kind("Pen"));
  await stroke(layer(container), [
    [200, 450],
    [600, 450],
    [300, 500],
  ]);
  expect(act).toHaveBeenCalledWith({
    type: "addStroke",
    page: 1,
    place: { x: 0.5, y: 0.25 },
    points: [{ x: 1, y: 0.25 }],
    color: "blue",
    thickness: "medium",
  });
});

test("only the left button draws, and a lost pointer draws nothing", async () => {
  const { act, user, container } = setup();
  await user.click(annotate());
  await user.click(kind("Pen"));
  const pen = layer(container);
  await fireEvent.pointerDown(pen, { pointerId: 1, button: 2 });
  await fireEvent.pointerUp(pen, { pointerId: 1, button: 2 });
  await fireEvent.pointerDown(pen, { pointerId: 1, button: 0 });
  await fireEvent.pointerCancel(pen, { pointerId: 1 });
  await fireEvent.pointerUp(pen, { pointerId: 1, button: 0 });
  // The Pen places no text.
  await fireEvent.click(pen, { clientX: 10, clientY: 310 });
  expect(act).not.toHaveBeenCalled();
  expect(screen.queryByRole("textbox")).not.toBeInTheDocument();
});

test("while Annotating, Delete removes the focused stroke", async () => {
  const { act, user } = setup({ annotations: [line()] });
  await user.click(annotate());
  const shown = button("Stroke on page 1");
  shown.focus();
  await user.keyboard("{Enter}");
  expect(act).not.toHaveBeenCalled();
  await user.keyboard("{Delete}");
  expect(act).toHaveBeenCalledWith({ type: "removeAnnotation", id: 7 });
});

test("the Eraser removes what it passes over, as one step", async () => {
  const { act, user, container } = setup({
    annotations: [line(), note(), line({ id: 9 })],
  });
  await user.click(annotate());
  await user.click(kind("Eraser"));
  const hit = (id: number) =>
    container.querySelector(`[data-annotation="${id}"]`)!;
  // Stands for the WebView's hit testing: the stroke 7 lies at x 150, the
  // text 4 at x 300.
  const seen: number[] = [];
  hitTest((x) => {
    seen.push(x);
    if (Math.abs(x - 150) <= 2) return [hit(7)];
    if (Math.abs(x - 300) <= 2) return [hit(4).firstElementChild!, hit(4)];
    return [];
  });
  const eraser = layer(container);
  await fireEvent.pointerDown(eraser, {
    pointerId: 1,
    button: 0,
    clientX: 100,
    clientY: 400,
  });
  await fireEvent.pointerMove(eraser, {
    pointerId: 1,
    clientX: 160,
    clientY: 400,
  });
  // Erased at once, but nothing sent until the pass ends.
  expect(
    screen.getAllByRole("button", { name: "Stroke on page 1" }),
  ).toHaveLength(1);
  expect(act).not.toHaveBeenCalled();
  // A quick move is looked along, every few pixels.
  await fireEvent.pointerMove(eraser, {
    pointerId: 1,
    clientX: 400,
    clientY: 400,
  });
  expect(seen.filter((x) => x > 160 && x <= 400).length).toBeGreaterThan(40);
  expect(
    screen.queryByRole("button", { name: "Annotation on page 1: palm mute" }),
  ).not.toBeInTheDocument();
  await fireEvent.pointerUp(eraser, { pointerId: 1, button: 0 });
  expect(act).toHaveBeenCalledWith({ type: "eraseAnnotations", ids: [7, 4] });
});

test("a pass of the Eraser over nothing, or lost, erases nothing", async () => {
  const { act, user, container } = setup({ annotations: [line()] });
  await user.click(annotate());
  await user.click(kind("Eraser"));
  const target = container.querySelector('[data-annotation="7"]')!;
  hitTest(() => [target]);
  const eraser = layer(container);
  await fireEvent.pointerDown(eraser, { pointerId: 1, button: 0 });
  await fireEvent.pointerCancel(eraser, { pointerId: 1 });
  expect(button("Stroke on page 1")).toBeInTheDocument();
  hitTest(() => []);
  await fireEvent.pointerDown(eraser, { pointerId: 1, button: 0 });
  await fireEvent.pointerUp(eraser, { pointerId: 1, button: 0 });
  expect(act).not.toHaveBeenCalled();
});
