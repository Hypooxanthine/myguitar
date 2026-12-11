// Drives the Annotations of the viewer as a user would: by accessible
// names, clicks, drags and keys.
import { fireEvent, render, screen } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { flushSync } from "svelte";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import Viewer from "./Viewer.svelte";
import type { AnnotationView, OpenScoreView } from "./backend";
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
  vi.stubGlobal("ResizeObserver", FakeResizeObserver);
  vi.stubGlobal("devicePixelRatio", 1);
});

afterEach(() => {
  vi.unstubAllGlobals();
  FakeResizeObserver.all.clear();
});

function note(changes: Partial<AnnotationView> = {}): AnnotationView {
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
