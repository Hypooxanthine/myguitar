// Drives the viewer as a user would: by accessible names, clicks and keys.
import { fireEvent, render, screen } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { flushSync } from "svelte";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import Viewer from "./Viewer.svelte";
import type { OpenScoreView } from "./backend";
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
  vi.useRealTimers();
  FakeResizeObserver.all.clear();
});

function setup(score: OpenScoreView | null = openScoreView()) {
  const act = vi.fn();
  const user = userEvent.setup(
    vi.isFakeTimers() ? { advanceTimers: vi.advanceTimersByTime } : {},
  );
  const result = render(Viewer, { view: { score }, act });
  const show = (score: OpenScoreView | null) =>
    result.rerender({ view: { score }, act });
  return { act, user, show, ...result };
}

const button = (name: string) => screen.getByRole("button", { name });

/** The page being fetched, not shown yet. */
function loading(container: HTMLElement): HTMLImageElement | null {
  return container.querySelector<HTMLImageElement>("img[hidden]");
}

/** Lets the page being fetched arrive. */
async function arrive(container: HTMLElement) {
  await fireEvent.load(loading(container)!);
}

test("without an open score, it tells where to open one", () => {
  setup(null);
  expect(screen.getByRole("heading", { name: "Viewer" })).toBeInTheDocument();
  expect(
    screen.getByText("Open a score from the Library."),
  ).toBeInTheDocument();
  expect(screen.queryByRole("button")).not.toBeInTheDocument();
});

test("shows the page at the size of its area, in device pixels", async () => {
  vi.stubGlobal("devicePixelRatio", 1.5);
  const { container } = setup();
  expect(loading(container)).toBeNull();
  resize(400, 600.4);
  expect(loading(container)).toHaveAttribute(
    "src",
    "http://score.localhost/1/3?width=600&height=901",
  );
  expect(screen.queryByRole("img")).not.toBeInTheDocument();
  await arrive(container);
  const page = screen.getByRole("img", { name: "Layla, page 3 of 7" });
  expect(page).toHaveAttribute(
    "src",
    "http://score.localhost/1/3?width=600&height=901",
  );
  expect(loading(container)).toBeNull();
});

test("never asks for more than the backend renders", () => {
  vi.stubGlobal("devicePixelRatio", 2);
  const { container } = setup();
  resize(3000, 0.2);
  expect(loading(container)).toHaveAttribute(
    "src",
    "http://score.localhost/1/3?width=4096&height=1",
  );
});

test("an area without size asks for nothing", () => {
  const { container } = setup();
  resize(0, 600);
  expect(loading(container)).toBeNull();
});

test("the page shown stays until the next one arrives", async () => {
  const { container, show } = setup();
  resize(400, 600);
  await arrive(container);
  await show(openScoreView({ page: 4 }));
  expect(screen.getByRole("img", { name: "Layla, page 3 of 7" })).toBeVisible();
  expect(loading(container)).toHaveAttribute(
    "src",
    "http://score.localhost/1/4?width=400&height=600",
  );
  await arrive(container);
  expect(
    screen.getByRole("img", { name: "Layla, page 4 of 7" }),
  ).toBeInTheDocument();
});

test("after a resize, the page is asked again once the size settles", async () => {
  vi.useFakeTimers();
  const { container } = setup();
  resize(400, 600);
  await arrive(container);
  resize(500, 700);
  resize(800, 1000);
  expect(loading(container)).toBeNull();
  vi.advanceTimersByTime(149);
  flushSync();
  expect(loading(container)).toBeNull();
  vi.advanceTimersByTime(1);
  flushSync();
  expect(loading(container)).toHaveAttribute(
    "src",
    "http://score.localhost/1/3?width=800&height=1000",
  );
});

test("a page that fails to arrive says so", async () => {
  const { container } = setup();
  resize(400, 600);
  await fireEvent.error(loading(container)!);
  expect(screen.getByRole("alert")).toHaveTextContent(
    "This page cannot be shown.",
  );
});

test("tells the page and the page count", () => {
  setup();
  expect(screen.getByRole("status")).toHaveTextContent("Page 3 of 7");
  expect(screen.getByText("3 / 7")).toBeInTheDocument();
});

test("the buttons turn the pages", async () => {
  const { act, user } = setup();
  for (const [name, type] of [
    ["First page", "firstPage"],
    ["Previous page", "previousPage"],
    ["Next page", "nextPage"],
    ["Last page", "lastPage"],
  ]) {
    await user.click(button(name));
    expect(act).toHaveBeenLastCalledWith({ type });
  }
});

test("no button goes past the first or the last page", async () => {
  const { show } = setup(openScoreView({ page: 1 }));
  expect(button("First page")).toBeDisabled();
  expect(button("Previous page")).toBeDisabled();
  expect(button("Next page")).toBeEnabled();
  await show(openScoreView({ page: 7 }));
  expect(button("Next page")).toBeDisabled();
  expect(button("Last page")).toBeDisabled();
  expect(button("First page")).toBeEnabled();
});

test("keys turn the pages like the buttons", async () => {
  const { act, user } = setup();
  for (const [key, type] of [
    ["{ArrowRight}", "nextPage"],
    ["{PageDown}", "nextPage"],
    ["{ArrowLeft}", "previousPage"],
    ["{PageUp}", "previousPage"],
    ["{Home}", "firstPage"],
    ["{End}", "lastPage"],
  ]) {
    await user.keyboard(key);
    expect(act).toHaveBeenLastCalledWith({ type });
  }
  act.mockClear();
  await user.keyboard("{Control>}{ArrowRight}{/Control}a");
  expect(act).not.toHaveBeenCalled();
});

test("keys do nothing past the first or the last page", async () => {
  const { act, user } = setup(openScoreView({ page: 7 }));
  await user.keyboard("{ArrowRight}{End}");
  expect(act).not.toHaveBeenCalled();
});

test("a key already handled elsewhere turns no page", async () => {
  const { act } = setup();
  const event = new KeyboardEvent("keydown", {
    key: "ArrowRight",
    cancelable: true,
  });
  event.preventDefault();
  window.dispatchEvent(event);
  expect(act).not.toHaveBeenCalled();
});

test("a score that cannot be read says why, with nothing to turn", () => {
  const { container } = setup(
    openScoreView({ pages: null, page: 1, problem: "damaged" }),
  );
  resize(400, 600);
  expect(screen.getByRole("alert")).toHaveTextContent(
    "This score cannot be shown: damaged",
  );
  expect(screen.getByRole("heading", { name: "Layla" })).toBeInTheDocument();
  expect(screen.queryByRole("button")).not.toBeInTheDocument();
  expect(loading(container)).toBeNull();
});

/** The scrolling area that holds the page. */
const area = () => screen.getByRole("region", { name: "Page" });

test("at a width zoom, the page is that share of the area's width", async () => {
  vi.stubGlobal("devicePixelRatio", 1.5);
  const { container } = setup(openScoreView({ zoom: 150 }));
  resize(400, 600);
  expect(loading(container)).toHaveAttribute(
    "src",
    "http://score.localhost/1/3?width=900&height=4096",
  );
  await arrive(container);
  const page = screen.getByRole("img", { name: "Layla, page 3 of 7" });
  expect(page).toHaveStyle({ width: "600px" });
});

test("a zoom beyond what the backend renders is scaled up", async () => {
  vi.stubGlobal("devicePixelRatio", 2);
  const { container } = setup(openScoreView({ zoom: 300 }));
  resize(1000, 600);
  expect(loading(container)).toHaveAttribute(
    "src",
    "http://score.localhost/1/3?width=4096&height=4096",
  );
  await arrive(container);
  expect(screen.getByRole("img")).toHaveStyle({ width: "3000px" });
});

test("a new zoom scales the page shown until the sharp one arrives", async () => {
  const { container, show } = setup();
  resize(400, 600);
  await arrive(container);
  const page = screen.getByRole("img", { name: "Layla, page 3 of 7" });
  expect(page.style.width).toBe("");
  await show(openScoreView({ zoom: 200 }));
  expect(page).toHaveStyle({ width: "800px" });
  expect(loading(container)).toHaveAttribute(
    "src",
    "http://score.localhost/1/3?width=800&height=4096",
  );
});

test("the zoom buttons tell the zoom and change it", async () => {
  const { act, user, show } = setup();
  expect(button("Whole page")).toHaveAttribute("aria-pressed", "true");
  expect(button("Full width")).toHaveAttribute("aria-pressed", "false");
  expect(button("Zoom out")).toBeDisabled();
  expect(screen.getByText("Whole page", { selector: "span" })).toBeVisible();
  await user.click(button("Full width"));
  expect(act).toHaveBeenLastCalledWith({ type: "setZoom", zoom: 100 });
  await user.click(button("Zoom in"));
  expect(act).toHaveBeenLastCalledWith({ type: "zoomIn" });
  await show(openScoreView({ zoom: 100 }));
  expect(button("Full width")).toHaveAttribute("aria-pressed", "true");
  expect(button("Whole page")).toHaveAttribute("aria-pressed", "false");
  await user.click(button("Whole page"));
  expect(act).toHaveBeenLastCalledWith({ type: "setZoom", zoom: "wholePage" });
  await show(openScoreView({ zoom: 300 }));
  expect(screen.getByText("300 %")).toBeVisible();
  expect(button("Zoom in")).toBeDisabled();
  await user.click(button("Zoom out"));
  expect(act).toHaveBeenLastCalledWith({ type: "zoomOut" });
});

test("Ctrl with plus, minus and 0 zooms like the buttons", async () => {
  const { act, user, show } = setup();
  await user.keyboard("{Control>}-{/Control}");
  expect(act).not.toHaveBeenCalled();
  await user.keyboard("{Control>}={/Control}");
  expect(act).toHaveBeenLastCalledWith({ type: "zoomIn" });
  await show(openScoreView({ zoom: 150 }));
  await user.keyboard("{Control>}-{/Control}");
  expect(act).toHaveBeenLastCalledWith({ type: "zoomOut" });
  await user.keyboard("{Control>}0{/Control}");
  expect(act).toHaveBeenLastCalledWith({ type: "setZoom", zoom: "wholePage" });
});

test("a zoom key is kept from the WebView even when it does nothing", () => {
  setup(openScoreView({ zoom: 300 }));
  const event = new KeyboardEvent("keydown", {
    key: "+",
    code: "Equal",
    ctrlKey: true,
    cancelable: true,
  });
  window.dispatchEvent(event);
  expect(event.defaultPrevented).toBe(true);
});

test("Ctrl+wheel zooms one step per notch", async () => {
  const { act } = setup(openScoreView({ zoom: 150 }));
  await fireEvent.wheel(area(), { deltaY: -100, ctrlKey: true });
  expect(act).toHaveBeenLastCalledWith({ type: "zoomIn" });
  await fireEvent.wheel(area(), { deltaY: 120, ctrlKey: true });
  expect(act).toHaveBeenLastCalledWith({ type: "zoomOut" });
  expect(act).toHaveBeenCalledTimes(2);
});

test("a pinch zooms once its small steps add up to a notch", async () => {
  const { act } = setup(openScoreView({ zoom: 150 }));
  await fireEvent.wheel(area(), { deltaY: -30, ctrlKey: true });
  expect(act).not.toHaveBeenCalled();
  await fireEvent.wheel(area(), { deltaY: -30, ctrlKey: true });
  expect(act).toHaveBeenLastCalledWith({ type: "zoomIn" });
  await fireEvent.wheel(area(), { deltaY: -30, ctrlKey: true });
  expect(act).toHaveBeenCalledTimes(1);
});

test("Ctrl+wheel does not zoom past the ends, the plain wheel never", async () => {
  const { act } = setup();
  const zoomOut = new WheelEvent("wheel", {
    deltaY: 100,
    ctrlKey: true,
    cancelable: true,
  });
  area().dispatchEvent(zoomOut);
  expect(zoomOut.defaultPrevented).toBe(true);
  const scroll = new WheelEvent("wheel", { deltaY: -100, cancelable: true });
  area().dispatchEvent(scroll);
  expect(scroll.defaultPrevented).toBe(false);
  expect(act).not.toHaveBeenCalled();
});
