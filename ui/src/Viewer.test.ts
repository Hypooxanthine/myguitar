// Drives the viewer as a user would: by accessible names, clicks and keys.
import {
  cleanup,
  fireEvent,
  render,
  screen,
  within,
} from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { flushSync, tick } from "svelte";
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

/** Lets the image being fetched arrive, `width` × `height` pixels: by
 * default a page 1.5 times as high as wide. */
async function arrive(container: HTMLElement, width = 400, height = 600) {
  const image = loading(container)!;
  Object.defineProperty(image, "naturalWidth", { value: width });
  Object.defineProperty(image, "naturalHeight", { value: height });
  await fireEvent.load(image);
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
  // The page, 400 × 600 CSS pixels, fits the area.
  expect(loading(container)).toHaveAttribute(
    "src",
    "http://score.localhost/1/3?width=600&height=900",
  );
  expect(screen.queryByRole("img")).not.toBeInTheDocument();
  await arrive(container);
  const page = screen.getByRole("img", { name: "Layla, page 3 of 7" });
  expect(page).toHaveAttribute(
    "src",
    "http://score.localhost/1/3?width=600&height=900",
  );
  expect(loading(container)).toBeNull();
});

test("a page is laid out from its size before it arrives", () => {
  const sizes = openScoreView().sizes;
  sizes[2] = [600, 400];
  const { container } = setup(openScoreView({ sizes }));
  resize(400, 600);
  expect(loading(container)).toHaveAttribute(
    "src",
    "http://score.localhost/1/3?width=400&height=267",
  );
});

test("never asks for more than the backend renders", () => {
  vi.stubGlobal("devicePixelRatio", 2);
  const { container } = setup(openScoreView({ zoom: 800 }));
  resize(1000, 600);
  // 3200 × 4800 CSS pixels, scaled down to 4096 pixels high.
  expect(loading(container)).toHaveAttribute(
    "src",
    "http://score.localhost/1/3?width=2731&height=4096",
  );
});

test("a page too small to see is still asked one pixel a side", () => {
  const { container } = setup();
  resize(3000, 0.2);
  expect(loading(container)).toHaveAttribute(
    "src",
    "http://score.localhost/1/3?width=1&height=1",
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

test("a lone resize, such as the tools shown, centres the page at once", async () => {
  vi.useFakeTimers();
  const { container } = setup();
  resize(800, 600);
  await arrive(container);
  const page = screen.getByRole("img", { name: "Layla, page 3 of 7" });
  expect(page.style.left).toBe("200px");
  resize(600, 600);
  flushSync();
  expect(page.style.left).toBe("100px");
  // The page keeps its size: nothing to render again.
  expect(loading(container)).toBeNull();
});

test("a resize in steps, such as full screen, places the page at each step", async () => {
  vi.useFakeTimers();
  const { container } = setup();
  resize(800, 600);
  await arrive(container);
  const page = screen.getByRole("img", { name: "Layla, page 3 of 7" });
  resize(700, 600);
  resize(600, 700);
  flushSync();
  expect(page.style.left).toBe("66.6667px");
  expect(page.style.width).toBe("466.667px");
  expect(page.style.height).toBe("700px");
});

test("during a resize, the page is asked again once the size settles", async () => {
  vi.useFakeTimers();
  const { container } = setup();
  resize(400, 600);
  await arrive(container);
  resize(450, 650);
  expect(loading(container)).toBeNull();
  vi.advanceTimersByTime(150);
  flushSync();
  await arrive(container, 433, 650);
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
    "http://score.localhost/1/3?width=667&height=1000",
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

test("at a percentage, the page is that share of the whole page", async () => {
  vi.stubGlobal("devicePixelRatio", 1.5);
  const { container } = setup(openScoreView({ zoom: 150 }));
  resize(800, 600);
  // The whole page is 400 × 600 CSS pixels.
  expect(loading(container)).toHaveAttribute(
    "src",
    "http://score.localhost/1/3?width=900&height=1350",
  );
  await arrive(container, 900, 1350);
  const page = screen.getByRole("img", { name: "Layla, page 3 of 7" });
  expect(page).toHaveStyle({ width: "600px" });
});

test("Full width fills the width of the area", async () => {
  const { container } = setup(openScoreView({ zoom: "fullWidth" }));
  resize(800, 600);
  expect(loading(container)).toHaveAttribute(
    "src",
    "http://score.localhost/1/3?width=800&height=1200",
  );
  await arrive(container, 800, 1200);
  expect(screen.getByRole("img")).toHaveStyle({ width: "800px" });
  expect(screen.getByText("200 %")).toBeVisible();
});

test("a zoom beyond what the backend renders is scaled up", async () => {
  vi.stubGlobal("devicePixelRatio", 2);
  const { container } = setup(openScoreView({ zoom: 800 }));
  resize(1000, 600);
  await arrive(container, 2731, 4096);
  // The whole page is 400 CSS pixels wide.
  expect(screen.getByRole("img")).toHaveStyle({ width: "3200px" });
});

test("a new zoom scales the page shown until the sharp one arrives", async () => {
  const { container, show } = setup();
  resize(800, 600);
  await arrive(container);
  const page = screen.getByRole("img", { name: "Layla, page 3 of 7" });
  expect(page).toHaveStyle({ width: "400px" });
  await show(openScoreView({ zoom: 200 }));
  expect(page).toHaveStyle({ width: "800px" });
  expect(loading(container)).toHaveAttribute(
    "src",
    "http://score.localhost/1/3?width=800&height=1200",
  );
});

test("the zoom buttons tell the zoom and step along the ladder", async () => {
  const { act, user, show, container } = setup();
  resize(800, 600);
  await arrive(container);
  expect(button("Whole page")).toHaveAttribute("aria-pressed", "true");
  expect(button("Full width")).toHaveAttribute("aria-pressed", "false");
  expect(button("Zoom out")).toBeDisabled();
  expect(screen.getByText("100 %")).toBeVisible();
  await user.click(button("Full width"));
  expect(act).toHaveBeenLastCalledWith({ type: "setZoom", zoom: "fullWidth" });
  await user.click(button("Zoom in"));
  expect(act).toHaveBeenLastCalledWith({ type: "setZoom", zoom: 125 });
  // Full width is 200 % of this page here: it steps from there.
  await show(openScoreView({ zoom: "fullWidth" }));
  expect(button("Full width")).toHaveAttribute("aria-pressed", "true");
  expect(button("Whole page")).toHaveAttribute("aria-pressed", "false");
  await user.click(button("Zoom in"));
  expect(act).toHaveBeenLastCalledWith({ type: "setZoom", zoom: 300 });
  await user.click(button("Zoom out"));
  expect(act).toHaveBeenLastCalledWith({ type: "setZoom", zoom: 150 });
  await user.click(button("Whole page"));
  expect(act).toHaveBeenLastCalledWith({ type: "setZoom", zoom: "wholePage" });
  await show(openScoreView({ zoom: 800 }));
  expect(screen.getByText("800 %")).toBeVisible();
  expect(button("Zoom in")).toBeDisabled();
  await user.click(button("Zoom out"));
  expect(act).toHaveBeenLastCalledWith({ type: "setZoom", zoom: 600 });
  await show(openScoreView({ zoom: 125 }));
  await user.click(button("Zoom out"));
  expect(act).toHaveBeenLastCalledWith({ type: "setZoom", zoom: "wholePage" });
});

test("Full width counts as 100 % until the size of the area is known", () => {
  setup(openScoreView({ zoom: "fullWidth" }));
  expect(screen.getByText("100 %")).toBeVisible();
  expect(button("Zoom out")).toBeDisabled();
});

test("Ctrl with plus, minus and 0 zooms like the buttons", async () => {
  const { act, user, show } = setup();
  await user.keyboard("{Control>}-{/Control}");
  await user.keyboard("{Control>}0{/Control}");
  expect(act).not.toHaveBeenCalled();
  await user.keyboard("{Control>}={/Control}");
  expect(act).toHaveBeenLastCalledWith({ type: "setZoom", zoom: 125 });
  await show(openScoreView({ zoom: 150 }));
  await user.keyboard("{Control>}-{/Control}");
  expect(act).toHaveBeenLastCalledWith({ type: "setZoom", zoom: 125 });
  await user.keyboard("{Control>}0{/Control}");
  expect(act).toHaveBeenLastCalledWith({ type: "setZoom", zoom: "wholePage" });
});

test("a zoom key is kept from the WebView even when it does nothing", () => {
  setup(openScoreView({ zoom: 800 }));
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
  expect(act).toHaveBeenLastCalledWith({ type: "setZoom", zoom: 200 });
  await fireEvent.wheel(area(), { deltaY: 120, ctrlKey: true });
  expect(act).toHaveBeenLastCalledWith({ type: "setZoom", zoom: 125 });
  expect(act).toHaveBeenCalledTimes(2);
});

test("a pinch zooms once its small steps add up to a notch", async () => {
  const { act } = setup(openScoreView({ zoom: 150 }));
  await fireEvent.wheel(area(), { deltaY: -30, ctrlKey: true });
  expect(act).not.toHaveBeenCalled();
  await fireEvent.wheel(area(), { deltaY: -30, ctrlKey: true });
  expect(act).toHaveBeenLastCalledWith({ type: "setZoom", zoom: 200 });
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

/** Lays the area out as a browser would, which jsdom does not: at the
 * window's corner, `width` × `height`, scrollable. Returns the area. */
function layOut(width: number, height: number): HTMLElement {
  const region = area();
  for (const key of ["scrollLeft", "scrollTop"]) {
    if (!Object.getOwnPropertyDescriptor(region, key)) {
      Object.defineProperty(region, key, { value: 0, writable: true });
    }
  }
  region.getBoundingClientRect = () =>
    ({ left: 0, top: 0, width, height }) as DOMRect;
  return region;
}

test("the zoom buttons keep the centre of the view in place", async () => {
  const { container, show, user } = setup(openScoreView({ zoom: "fullWidth" }));
  resize(400, 600);
  await arrive(container);
  const region = layOut(400, 600);
  region.scrollTop = 150;
  await user.click(button("Zoom in"));
  await show(openScoreView({ zoom: 200 }));
  expect([region.scrollLeft, region.scrollTop]).toEqual([200, 600]);
});

test("Ctrl+wheel keeps the point under the cursor in place", async () => {
  const { container, show } = setup(openScoreView({ zoom: "fullWidth" }));
  resize(400, 600);
  await arrive(container);
  const region = layOut(400, 600);
  await fireEvent.wheel(region, {
    deltaY: -100,
    ctrlKey: true,
    clientX: 100,
    clientY: 60,
  });
  await show(openScoreView({ zoom: 200 }));
  expect([region.scrollLeft, region.scrollTop]).toEqual([100, 60]);
});

test("a zoom that does not come keeps the view where it is", async () => {
  const { container, show, user } = setup(openScoreView({ zoom: "fullWidth" }));
  resize(400, 600);
  await arrive(container);
  const region = layOut(400, 600);
  await user.click(button("Zoom in"));
  await show(openScoreView({ zoom: "fullWidth", page: 4 }));
  expect([region.scrollLeft, region.scrollTop]).toEqual([0, 0]);
});

test("turning a page shows the top of the new one, at the same left", async () => {
  const { container, show } = setup(openScoreView({ zoom: 200 }));
  resize(400, 600);
  await arrive(container);
  const region = layOut(400, 600);
  region.scrollLeft = 120;
  region.scrollTop = 500;
  await show(openScoreView({ zoom: 200, page: 4 }));
  expect(region.scrollTop).toBe(500);
  await arrive(container);
  expect([region.scrollLeft, region.scrollTop]).toEqual([120, 0]);
});

test("a resize keeps the centre of the view in place", async () => {
  vi.useFakeTimers();
  const { container } = setup(openScoreView({ zoom: "fullWidth" }));
  resize(400, 600);
  await arrive(container);
  const region = layOut(400, 600);
  region.scrollTop = 150;
  layOut(800, 600);
  resize(800, 600);
  vi.advanceTimersByTime(150);
  flushSync();
  expect([region.scrollLeft, region.scrollTop]).toEqual([0, 600]);
});

test("holding the middle button drags the page under the cursor", async () => {
  const { container } = setup(openScoreView({ zoom: 200 }));
  resize(400, 600);
  await arrive(container);
  const region = layOut(400, 600);
  region.scrollLeft = 100;
  region.scrollTop = 100;
  const press = new MouseEvent("mousedown", {
    button: 1,
    clientX: 200,
    clientY: 200,
    cancelable: true,
    bubbles: true,
  });
  region.dispatchEvent(press);
  flushSync();
  expect(press.defaultPrevented).toBe(true);
  expect(region).toHaveClass("panning");
  await fireEvent.mouseMove(window, { clientX: 150, clientY: 260 });
  expect([region.scrollLeft, region.scrollTop]).toEqual([150, 40]);
  await fireEvent.mouseUp(window, { button: 1 });
  expect(region).not.toHaveClass("panning");
  await fireEvent.mouseMove(window, { clientX: 0, clientY: 0 });
  expect([region.scrollLeft, region.scrollTop]).toEqual([150, 40]);
});

test("other buttons do not drag the page", async () => {
  const { container } = setup(openScoreView({ zoom: 200 }));
  resize(400, 600);
  await arrive(container);
  const region = layOut(400, 600);
  const press = new MouseEvent("mousedown", {
    button: 0,
    cancelable: true,
    bubbles: true,
  });
  region.dispatchEvent(press);
  expect(press.defaultPrevented).toBe(false);
  await fireEvent.mouseMove(window, { clientX: 150, clientY: 260 });
  await fireEvent.mouseUp(window, { button: 0 });
  expect([region.scrollLeft, region.scrollTop]).toEqual([0, 0]);
});

/** The sharp region shown over a zoomed page, if any. */
function sharp(container: HTMLElement): HTMLImageElement | null {
  return container.querySelector<HTMLImageElement>("img.region");
}

/** Scrolls the area to (`left`, `top`) and lets the scrolling settle. */
async function scrollTo(region: HTMLElement, left: number, top: number) {
  region.scrollLeft = left;
  region.scrollTop = top;
  await fireEvent.scroll(region);
  vi.advanceTimersByTime(150);
  flushSync();
}

test("a page zoomed past its render shows the seen region sharp", async () => {
  vi.useFakeTimers();
  // 3200 × 4800 CSS pixels, rendered 2731 pixels wide.
  const { container } = setup(openScoreView({ zoom: 800 }));
  resize(400, 600);
  const region = layOut(400, 600);
  await arrive(container);
  const seen =
    "http://score.localhost/1/3?pageWidth=3200&left=0&top=0&width=400&height=600";
  expect(loading(container)).toHaveAttribute("src", seen);
  region.scrollLeft = 100;
  await fireEvent.scroll(region);
  expect(loading(container)).toHaveAttribute("src", seen);
  await scrollTo(region, 100, 200);
  expect(loading(container)).toHaveAttribute(
    "src",
    "http://score.localhost/1/3?pageWidth=3200&left=100&top=200&width=400&height=600",
  );
  expect(sharp(container)).toBeNull();
  await arrive(container);
  expect(sharp(container)).toHaveStyle({
    left: "100px",
    top: "200px",
    width: "400px",
    height: "600px",
  });
});

test("a region is asked in device pixels, within the page", async () => {
  vi.useFakeTimers();
  vi.stubGlobal("devicePixelRatio", 2);
  const { container } = setup(openScoreView({ zoom: 800 }));
  resize(400, 600);
  await arrive(container);
  // The page is 3200 × 4800 CSS pixels: 6400 device pixels wide.
  await scrollTo(layOut(400, 600), 400, 600);
  expect(loading(container)).toHaveAttribute(
    "src",
    "http://score.localhost/1/3?pageWidth=6400&left=800&top=1200&width=800&height=1200",
  );
});

test("the sharp region leaves with its zoom or its page", async () => {
  vi.useFakeTimers();
  const { container, show } = setup(openScoreView({ zoom: 800 }));
  resize(400, 600);
  await arrive(container);
  await scrollTo(layOut(400, 600), 0, 0);
  await arrive(container);
  expect(sharp(container)).not.toBeNull();
  await show(openScoreView({ zoom: 600 }));
  expect(sharp(container)).toBeNull();
  await show(openScoreView({ zoom: 800, page: 4 }));
  expect(sharp(container)).toBeNull();
  await show(openScoreView({ zoom: 800 }));
  expect(sharp(container)).not.toBeNull();
});

test("a page rendered sharp enough asks for no region", async () => {
  vi.useFakeTimers();
  const { container } = setup(openScoreView({ zoom: "fullWidth" }));
  resize(400, 600);
  await arrive(container);
  await scrollTo(layOut(400, 600), 0, 100);
  expect(loading(container)).toBeNull();
});

test("only a zoomed page can scroll", async () => {
  const { show } = setup();
  expect(area()).toHaveClass("fit");
  resize(400, 600);
  await show(openScoreView({ zoom: "fullWidth" }));
  expect(area()).not.toHaveClass("fit");
});

test("the whole page asks for no region", async () => {
  vi.useFakeTimers();
  const { container } = setup();
  resize(400, 600);
  await arrive(container);
  await scrollTo(layOut(400, 600), 0, 0);
  expect(loading(container)).toBeNull();
});

test("a region that fails to arrive leaves the page as it is", async () => {
  vi.useFakeTimers();
  const { container } = setup(openScoreView({ zoom: 800 }));
  resize(400, 600);
  await arrive(container);
  await scrollTo(layOut(400, 600), 0, 0);
  await fireEvent.error(loading(container)!);
  expect(sharp(container)).toBeNull();
  expect(screen.queryByRole("alert")).not.toBeInTheDocument();
});

test("once scrolling settles, the backend learns where the view is", async () => {
  vi.useFakeTimers();
  const { act, container } = setup(openScoreView({ zoom: 200 }));
  resize(400, 600);
  await arrive(container);
  const region = layOut(400, 600);
  await scrollTo(region, 200, 300);
  expect(act).toHaveBeenLastCalledWith({
    type: "setPlace",
    page: 3,
    place: { x: 0.5, y: 0.5 },
  });
});

test("a place the backend already has is not sent again", async () => {
  vi.useFakeTimers();
  const { act, container } = setup(
    openScoreView({ zoom: 200, place: { x: 0.5, y: 0.5 } }),
  );
  resize(400, 600);
  await arrive(container);
  const region = layOut(400, 600);
  act.mockClear();
  await scrollTo(region, 200, 300);
  expect(act).not.toHaveBeenCalled();
  await scrollTo(region, 200, 2000);
  expect(act).toHaveBeenLastCalledWith({
    type: "setPlace",
    page: 3,
    place: { x: 0.5, y: 1 },
  });
});

test("a page comes back at the place the backend gives", async () => {
  const { container } = setup(
    openScoreView({ zoom: 200, place: { x: 0.5, y: 0.5 } }),
  );
  resize(400, 600);
  // Laid out ahead, as the page must be when it arrives.
  const region = area();
  for (const key of ["scrollLeft", "scrollTop"]) {
    Object.defineProperty(region, key, { value: 0, writable: true });
  }
  region.getBoundingClientRect = () =>
    ({ left: 0, top: 0, width: 400, height: 600 }) as DOMRect;
  const page = vi
    .spyOn(HTMLImageElement.prototype, "getBoundingClientRect")
    .mockImplementation(function (this: HTMLImageElement) {
      const width = parseFloat(this.style.width) || 400;
      return {
        left: -region.scrollLeft,
        top: -region.scrollTop,
        width,
        height: width * 1.5,
      } as DOMRect;
    });
  await arrive(container);
  page.mockRestore();
  expect([region.scrollLeft, region.scrollTop]).toEqual([200, 300]);
});

const TWO_ODD = { pagesPerSpread: 2, firstPageOfMusic: 1 };
const TWO_EVEN = { pagesPerSpread: 2, firstPageOfMusic: 2 };

test("a Spread shows its pages side by side once both pages arrive", async () => {
  const { container } = setup(openScoreView({ ...TWO_ODD }));
  resize(400 + 4 + 400, 600);
  const asked = [...container.querySelectorAll("img[hidden]")].map((image) =>
    image.getAttribute("src"),
  );
  expect(asked).toEqual([
    "http://score.localhost/1/3?width=400&height=600",
    "http://score.localhost/1/4?width=400&height=600",
  ]);
  await arrive(container);
  expect(screen.queryByRole("img")).not.toBeInTheDocument();
  await arrive(container);
  const left = screen.getByRole("img", { name: "Layla, page 3 of 7" });
  const right = screen.getByRole("img", { name: "Layla, page 4 of 7" });
  expect(left).toHaveStyle({ left: "0px", top: "0px", width: "400px" });
  expect(right).toHaveStyle({ left: "404px", top: "0px", width: "400px" });
});

test("tells the pages of the Spread", async () => {
  const { show } = setup(openScoreView({ ...TWO_ODD }));
  expect(screen.getByRole("status")).toHaveTextContent("Pages 3–4 of 7");
  expect(screen.getByText("3–4 / 7")).toBeInTheDocument();
  await show(openScoreView({ page: 1, ...TWO_EVEN }));
  expect(screen.getByRole("status")).toHaveTextContent("Page 1 of 7");
  await show(
    openScoreView({ page: 3, pagesPerSpread: 3, firstPageOfMusic: 3 }),
  );
  expect(screen.getByRole("status")).toHaveTextContent("Pages 3–5 of 7");
  expect(screen.getByText("3–5 / 7")).toBeInTheDocument();
});

test("no button goes past the last Spread", async () => {
  const { show } = setup(openScoreView({ page: 5, ...TWO_ODD }));
  expect(button("Next page")).toBeEnabled();
  await show(openScoreView({ page: 7, ...TWO_ODD }));
  expect(button("Next page")).toBeDisabled();
  await show(openScoreView({ page: 6, ...TWO_EVEN }));
  expect(button("Next page")).toBeDisabled();
});

test("the Pages per spread buttons choose how many pages are side by side", async () => {
  const { act, user, show } = setup();
  const group = screen.getByRole("group", { name: "Pages per spread" });
  const buttons = within(group).getAllByRole("button");
  expect(buttons.map((b) => b.textContent?.trim())).toEqual([
    "1",
    "2",
    "3",
    "4",
  ]);
  expect(button("1 page per spread")).toHaveAttribute("aria-pressed", "true");
  expect(button("3 pages per spread")).toHaveAttribute("aria-pressed", "false");
  await user.click(button("3 pages per spread"));
  expect(act).toHaveBeenLastCalledWith({
    type: "setPagesPerSpread",
    pagesPerSpread: 3,
  });
  await show(openScoreView({ pagesPerSpread: 3 }));
  expect(button("3 pages per spread")).toHaveAttribute("aria-pressed", "true");
  expect(button("1 page per spread")).toHaveAttribute("aria-pressed", "false");
});

test("a Spread lacking Cover pages leaves its left side empty", async () => {
  const { container } = setup(
    openScoreView({ page: 1, pagesPerSpread: 3, firstPageOfMusic: 3 }),
  );
  resize(3 * 400 + 2 * 4, 600);
  expect(screen.getByRole("status")).toHaveTextContent("Pages 1–2 of 7");
  while (loading(container)) await arrive(container);
  const first = screen.getByRole("img", { name: "Layla, page 1 of 7" });
  const second = screen.getByRole("img", { name: "Layla, page 2 of 7" });
  expect(first).toHaveStyle({ left: "404px", width: "400px" });
  expect(second).toHaveStyle({ left: "808px", width: "400px" });
});

/** Turns the wheel over the area by `deltaY`; returns whether the WebView
 * was kept from scrolling. */
function wheel(deltaY: number, init: WheelEventInit = {}): boolean {
  const event = new WheelEvent("wheel", { deltaY, cancelable: true, ...init });
  area().dispatchEvent(event);
  return event.defaultPrevented;
}

test("at Whole page, each notch of the wheel turns a page", async () => {
  const { act, container, show } = setup();
  resize(400, 600);
  layOut(400, 600);
  await arrive(container);
  expect(wheel(100)).toBe(true);
  expect(act).toHaveBeenLastCalledWith({ type: "nextPage" });
  wheel(100);
  await show(openScoreView({ page: 4 }));
  wheel(100);
  expect(act).toHaveBeenCalledTimes(1);
  await arrive(container);
  wheel(-100);
  expect(act).toHaveBeenLastCalledWith({ type: "previousPage" });
  expect(act).toHaveBeenCalledTimes(2);
});

test("a zoomed page scrolls with the wheel, then turns past its edge", async () => {
  const { act, container } = setup(openScoreView({ zoom: 200 }));
  resize(400, 600);
  const region = layOut(400, 600);
  await arrive(container);
  // The page is 1200 CSS pixels high.
  region.scrollTop = 300;
  expect(wheel(100)).toBe(false);
  region.scrollTop = 599.5;
  expect(wheel(30)).toBe(true);
  expect(wheel(-30)).toBe(false);
  expect(wheel(30)).toBe(true);
  expect(act).not.toHaveBeenCalled();
  expect(wheel(30)).toBe(true);
  expect(act).toHaveBeenLastCalledWith({ type: "nextPage" });
  region.scrollTop = 0;
  wheel(-120);
  expect(act).toHaveBeenCalledTimes(1);
});

test("the page before comes from its bottom", async () => {
  const { act, container, show } = setup(openScoreView({ zoom: 200 }));
  resize(400, 600);
  const region = layOut(400, 600);
  await arrive(container);
  region.scrollLeft = 50;
  wheel(-100);
  expect(act).toHaveBeenLastCalledWith({ type: "previousPage" });
  await show(openScoreView({ zoom: 200, page: 2 }));
  await arrive(container);
  await tick();
  expect([region.scrollLeft, region.scrollTop]).toEqual([50, 600]);
  await show(openScoreView({ zoom: 200, page: 3 }));
  await arrive(container);
  await tick();
  expect(region.scrollTop).toBe(0);
});

test("the wheel turns no page past the ends, sideways or continuously", async () => {
  const { act, container, show } = setup(openScoreView({ page: 7 }));
  resize(400, 600);
  layOut(400, 600);
  await arrive(container);
  wheel(100);
  wheel(100, { shiftKey: true });
  wheel(0, { deltaX: 100 });
  await show(openScoreView({ page: 7, scrolling: "vertical" }));
  expect(wheel(-100)).toBe(false);
  expect(act).not.toHaveBeenCalled();
});

/** Laid out Vertical from page 1, in a 400 × 600 area: each page is
 * 400 × 600 CSS pixels, 16 apart, the first 300 down, past half the area
 * of empty space. */
function vertical(changes: Partial<OpenScoreView> = {}) {
  const result = setup(
    openScoreView({ scrolling: "vertical", page: 1, ...changes }),
  );
  const region = layOut(400, 600);
  resize(400, 600);
  return { ...result, region };
}

/** The pages being fetched. */
function asked(container: HTMLElement): string[] {
  return [...container.querySelectorAll("img[hidden]")].map((image) =>
    image.getAttribute("src")!,
  );
}

test("Vertical lays every page in a column, rendering those near the view", async () => {
  const { container } = vertical();
  const content = container.querySelector<HTMLElement>(".content")!;
  expect(content).toHaveStyle({
    width: "400px",
    height: `${300 + 7 * 600 + 6 * 16 + 300}px`,
  });
  expect(asked(container)).toEqual([
    "http://score.localhost/1/1?width=400&height=600",
    "http://score.localhost/1/2?width=400&height=600",
  ]);
  expect(container.querySelectorAll("div.page")).toHaveLength(2);
  await arrive(container);
  await arrive(container);
  expect(screen.getByRole("img", { name: "Layla, page 2 of 7" })).toHaveStyle({
    top: "916px",
  });
  expect(container.querySelectorAll("div.page")).toHaveLength(0);
});

test("continuously, the view opens at the page and place the backend gives", () => {
  expect(vertical({ page: 3 }).region.scrollTop).toBe(300 + 1232);
  cleanup();
  const { region } = vertical({ page: 3, place: { x: 0.5, y: 0.75 } });
  expect(region.scrollTop).toBe(300 + 1232 + 450 - 300);
});

test("continuously, the page at the centre is told once scrolling settles", async () => {
  vi.useFakeTimers();
  const { act, region } = vertical();
  await scrollTo(region, 0, 300 + 1300);
  expect(act).toHaveBeenLastCalledWith({
    type: "setPlace",
    page: 3,
    place: { x: 0.5, y: 0.6133 },
  });
});

test("a place the Viewer scrolled to itself is not told", async () => {
  vi.useFakeTimers();
  const { act, region, show } = vertical();
  await show(openScoreView({ scrolling: "vertical", page: 2 }));
  expect(region.scrollTop).toBe(300 + 616);
  await scrollTo(region, 0, 300 + 616);
  expect(act).not.toHaveBeenCalled();
});

test("continuously, the pages far from the view are dropped", async () => {
  vi.useFakeTimers();
  const { container, region } = vertical();
  await arrive(container);
  await arrive(container);
  await scrollTo(region, 0, 3000);
  expect(screen.queryByRole("img", { name: "Layla, page 1 of 7" })).toBeNull();
  expect(asked(container)).toEqual([
    "http://score.localhost/1/4?width=400&height=600",
    "http://score.localhost/1/5?width=400&height=600",
    "http://score.localhost/1/6?width=400&height=600",
    "http://score.localhost/1/7?width=400&height=600",
  ]);
  await scrollTo(region, 0, 0);
  expect(asked(container)).toContain(
    "http://score.localhost/1/1?width=400&height=600",
  );
});

test("continuously, a page zoomed past its render is refined where seen", async () => {
  vi.useFakeTimers();
  const { container } = vertical({ zoom: 800 });
  await arrive(container);
  expect(asked(container)[0]).toBe(
    "http://score.localhost/1/1?pageWidth=3200&left=0&top=0&width=400&height=600",
  );
});

test("Horizontal, the wheel glides along the row, Shift+wheel up and down", async () => {
  const { region, show } = vertical();
  await show(openScoreView({ scrolling: "horizontal", page: 1, zoom: 200 }));
  // From the top left corner, before the empty space.
  region.scrollLeft = 0;
  region.scrollTop = 0;
  const glide = vi.fn();
  region.scrollTo = glide;
  expect(wheel(100)).toBe(true);
  expect(glide).toHaveBeenLastCalledWith({
    left: 100,
    top: 0,
    behavior: "smooth",
  });
  wheel(100);
  expect(glide).toHaveBeenLastCalledWith({
    left: 200,
    top: 0,
    behavior: "smooth",
  });
  wheel(-1000);
  wheel(100, { shiftKey: true });
  expect(glide).toHaveBeenLastCalledWith({
    left: 0,
    top: 100,
    behavior: "smooth",
  });
  expect(wheel(0, { deltaX: 50 })).toBe(false);
});

test("Full width shows at Whole page Horizontal, and cannot be chosen", async () => {
  const { show } = setup(
    openScoreView({ scrolling: "horizontal", zoom: "fullWidth" }),
  );
  expect(button("Full width")).toBeDisabled();
  expect(button("Whole page")).toHaveAttribute("aria-pressed", "true");
  expect(screen.getByText("100 %")).toBeVisible();
  await show(openScoreView({ scrolling: "vertical", zoom: "fullWidth" }));
  expect(button("Full width")).toBeEnabled();
  expect(button("Full width")).toHaveAttribute("aria-pressed", "true");
});

test("the Scrolling buttons choose how the pages move", async () => {
  const { act, user, show } = setup();
  expect(button("Page by page")).toHaveAttribute("aria-pressed", "true");
  await user.click(button("Page by page"));
  expect(act).not.toHaveBeenCalled();
  await user.click(button("Vertical"));
  expect(act).toHaveBeenLastCalledWith({
    type: "setScrolling",
    scrolling: "vertical",
  });
  await show(openScoreView({ scrolling: "vertical" }));
  expect(button("Vertical")).toHaveAttribute("aria-pressed", "true");
  await user.click(button("Horizontal"));
  expect(act).toHaveBeenLastCalledWith({
    type: "setScrolling",
    scrolling: "horizontal",
  });
});

test("the Spread time field sets the seconds per spread, refusing others", async () => {
  const { act, user, show } = setup();
  const field = () =>
    screen.getByRole("spinbutton", { name: "Seconds per spread" });
  expect(field()).toBeDisabled();
  expect(field()).toHaveAttribute(
    "title",
    "Autoscroll needs continuous scrolling",
  );
  await show(openScoreView({ scrolling: "vertical", spreadTime: 60 }));
  expect(field()).toBeEnabled();
  expect(field()).toHaveValue(60);
  await user.clear(field());
  await user.type(field(), "45");
  await user.tab();
  expect(act).toHaveBeenLastCalledWith({
    type: "setSpreadTime",
    spreadTime: 45,
  });
  act.mockClear();
  for (const wrong of ["0", "601", "2.5", "-3"]) {
    await user.clear(field());
    await user.type(field(), wrong);
    await user.tab();
    expect(field()).toHaveValue(60);
  }
  await user.clear(field());
  await user.tab();
  expect(field()).toHaveValue(60);
  expect(act).not.toHaveBeenCalled();
  await show(openScoreView({ scrolling: "horizontal", spreadTime: 90 }));
  expect(field()).toHaveValue(90);
});

test("the Spread time field is disabled for an unreadable score", () => {
  setup(
    openScoreView({
      scrolling: "vertical",
      pages: null,
      sizes: [],
      problem: "damaged",
    }),
  );
  expect(
    screen.queryByRole("spinbutton", { name: "Seconds per spread" }),
  ).toBeNull();
});

test("back to Page by page, the page shows afresh at its place", async () => {
  const { container, region, show } = vertical({ page: 2 });
  await show(openScoreView({ page: 2, zoom: 200, place: { x: 0.5, y: 0.5 } }));
  await arrive(container);
  expect([region.scrollLeft, region.scrollTop]).toEqual([200, 300]);
});

test("Page by page, then Vertical, then Page by page again, the page shows at once", async () => {
  const { container, show } = setup(openScoreView({ page: 1 }));
  layOut(400, 600);
  resize(400, 600);
  await arrive(container);
  await show(openScoreView({ scrolling: "vertical", page: 1 }));
  await arrive(container);
  await show(openScoreView({ page: 1 }));
  // Rendered at the same size Vertical: nothing to fetch again.
  expect(asked(container)).toEqual([]);
  expect(
    screen.getByRole("img", { name: "Layla, page 1 of 7" }),
  ).toBeInTheDocument();
});

test("back to Page by page, a Spread already rendered at its size shows at once", async () => {
  const { container, show } = setup(
    openScoreView({ scrolling: "vertical", page: 1, ...TWO_ODD }),
  );
  layOut(800, 600);
  resize(800, 600);
  while (loading(container)) await arrive(container);
  await show(openScoreView({ page: 1, ...TWO_ODD }));
  expect(asked(container)).toEqual([]);
  for (const page of [1, 2]) {
    expect(
      screen.getByRole("img", { name: `Layla, page ${page} of 7` }),
    ).toBeInTheDocument();
  }
});

/** A Link of `page`, at the second quarter of its width and an eighth of
 * its height from its middle, to the point (`x`, `y`) of page `to`. */
function link(page: number, to: number, x: number | null, y: number | null) {
  return {
    page,
    area: { left: 0.25, top: 0.5, right: 0.75, bottom: 0.625 },
    to: { page: to, x, y },
  };
}

test("a Link is a button over its area of the page", async () => {
  const { container } = setup(
    openScoreView({ links: [link(3, 5, null, 0), link(4, 1, null, 0)] }),
  );
  resize(400, 600);
  await arrive(container);
  const follow = button("Go to page 5");
  expect(follow).toHaveStyle({
    left: "100px",
    top: "300px",
    width: "200px",
    height: "75px",
  });
  expect(
    screen.queryByRole("button", { name: "Go to page 1" }),
  ).not.toBeInTheDocument();
});

test("following a Link shows its destination at the top of the view", async () => {
  const { act, container, user } = setup(
    openScoreView({ zoom: 200, links: [link(3, 5, null, 0.5)] }),
  );
  resize(400, 600);
  await arrive(container);
  layOut(400, 600);
  await user.click(button("Go to page 5"));
  // Page 5, 800 × 1200, scrolls at most to 600 down: its centre is then
  // at 900, and stays at the left.
  expect(act).toHaveBeenLastCalledWith({
    type: "followLink",
    page: 5,
    place: { x: 0.25, y: 0.75 },
  });
});

test("a Link is followed from the keyboard", async () => {
  const { act, container, user } = setup(
    openScoreView({ links: [link(3, 2, 0, 0)] }),
  );
  resize(400, 600);
  await arrive(container);
  layOut(400, 600);
  button("Go to page 2").focus();
  await user.keyboard("{Enter}");
  expect(act).toHaveBeenLastCalledWith({
    type: "followLink",
    page: 2,
    place: { x: 0.5, y: 0.5 },
  });
});

test("continuously, a Link leads to the page whose point is at the centre", async () => {
  const { act, user } = vertical({ links: [link(1, 3, null, 0.25)] });
  await user.click(button("Go to page 3"));
  // Page 3 starts at 1232: its quarter at the top puts its three quarters
  // at the centre.
  expect(act).toHaveBeenLastCalledWith({
    type: "followLink",
    page: 3,
    place: { x: 0.5, y: 0.75 },
  });
});

test("Page by page, another page comes at the place the backend gives", async () => {
  const { container, show } = setup(openScoreView({ zoom: 200 }));
  resize(400, 600);
  await arrive(container);
  const region = layOut(400, 600);
  await show(
    openScoreView({ zoom: 200, page: 5, place: { x: 0.25, y: 0.75 } }),
  );
  await arrive(container);
  expect([region.scrollLeft, region.scrollTop]).toEqual([0, 600]);
});

test("Page by page, a new place on the same page is shown, not its own", async () => {
  vi.useFakeTimers();
  const { act, container, show } = setup(openScoreView({ zoom: 200 }));
  resize(400, 600);
  await arrive(container);
  const region = layOut(400, 600);
  await scrollTo(region, 0, 100);
  const told = { x: 0.25, y: 0.3333 };
  expect(act).toHaveBeenLastCalledWith({
    type: "setPlace",
    page: 3,
    place: told,
  });
  await show(openScoreView({ zoom: 200, place: told }));
  expect([region.scrollLeft, region.scrollTop]).toEqual([0, 100]);
  await show(openScoreView({ zoom: 200, place: { x: 0.5, y: 0.75 } }));
  expect([region.scrollLeft, region.scrollTop]).toEqual([200, 600]);
});

test("continuously, a new place on the same page is shown", async () => {
  const { region, show } = vertical();
  expect(region.scrollTop).toBe(300);
  await show(
    openScoreView({
      scrolling: "vertical",
      page: 1,
      place: { x: 0.5, y: 0.75 },
    }),
  );
  expect(region.scrollTop).toBe(300 + 150);
});

test("every page has a ♪ button, pressed on the First page of music", async () => {
  const { container } = setup(openScoreView({ ...TWO_EVEN }));
  resize(400 + 4 + 400, 600);
  while (loading(container)) await arrive(container);
  const pressed = button("Page 2 is the first page of music");
  expect(pressed).toHaveAttribute("aria-pressed", "true");
  expect(pressed).toHaveTextContent("♪");
  const other = button("Make page 3 the first page of music");
  expect(other).toHaveAttribute("aria-pressed", "false");
  expect(other).toHaveStyle({ left: "404px", top: "0px" });
  expect(
    screen.queryByRole("button", { name: /page 4 the first page/ }),
  ).not.toBeInTheDocument();
});

test("the ♪ button makes its page the First page of music", async () => {
  const { act, container, user } = setup(openScoreView({ ...TWO_ODD }));
  resize(400 + 4 + 400, 600);
  while (loading(container)) await arrive(container);
  await user.click(button("Make page 4 the first page of music"));
  expect(act).toHaveBeenLastCalledWith({
    type: "setFirstPageOfMusic",
    page: 4,
  });
});

test("the ♪ button works from the keyboard", async () => {
  const { act, container, user } = setup();
  resize(400, 600);
  await arrive(container);
  button("Make page 3 the first page of music").focus();
  await user.keyboard("{Enter}");
  expect(act).toHaveBeenLastCalledWith({
    type: "setFirstPageOfMusic",
    page: 3,
  });
});

test("the pressed ♪ button sends nothing", async () => {
  const { act, container, user } = setup(openScoreView({ page: 1 }));
  resize(400, 600);
  await arrive(container);
  await user.click(button("Page 1 is the first page of music"));
  expect(act).not.toHaveBeenCalled();
});

test("the ♪ button sits above a Link in its corner", async () => {
  const { container } = setup(
    openScoreView({
      links: [
        {
          page: 3,
          area: { left: 0, top: 0, right: 1, bottom: 1 },
          to: { page: 5, x: null, y: null },
        },
      ],
    }),
  );
  resize(400, 600);
  await arrive(container);
  const follow = button("Go to page 5");
  const music = button("Make page 3 the first page of music");
  expect(follow.compareDocumentPosition(music)).toBe(
    Node.DOCUMENT_POSITION_FOLLOWING,
  );
});

test("continuously, every page in sight has its ♪ button", async () => {
  const { act, user } = vertical({ firstPageOfMusic: 2 });
  expect(button("Page 2 is the first page of music")).toHaveStyle({
    left: "0px",
    top: "916px",
  });
  await user.click(button("Make page 1 the first page of music"));
  expect(act).toHaveBeenLastCalledWith({
    type: "setFirstPageOfMusic",
    page: 1,
  });
});

/** Fake time, animation frames included. */
function fakeTime() {
  vi.useFakeTimers({
    toFake: [
      "setTimeout",
      "clearTimeout",
      "setInterval",
      "clearInterval",
      "Date",
      "performance",
      "requestAnimationFrame",
      "cancelAnimationFrame",
    ],
  });
}

const autoscroll = () => button("Autoscroll");

test("the Autoscroll is disabled in Page by page", () => {
  setup();
  expect(autoscroll()).toBeDisabled();
  expect(autoscroll()).toHaveAttribute(
    "title",
    "Autoscroll needs continuous scrolling",
  );
});

test("the Autoscroll moves one Spread per Spread time, until stopped", async () => {
  fakeTime();
  // Each Spread is a page and its gap: 616 pixels in 10 s.
  const { act, region, user } = vertical({ spreadTime: 10 });
  expect(autoscroll()).toHaveAttribute("title", "Autoscroll (Space)");
  await user.click(autoscroll());
  expect(autoscroll()).toHaveAttribute("aria-pressed", "true");
  vi.advanceTimersByTime(1000);
  expect(region.scrollTop).toBeCloseTo(300 + 61.6, -1);
  await user.click(autoscroll());
  expect(autoscroll()).toHaveAttribute("aria-pressed", "false");
  const stopped = region.scrollTop;
  vi.advanceTimersByTime(1000);
  expect(region.scrollTop).toBe(stopped);
  expect(act).not.toHaveBeenCalledWith(
    expect.objectContaining({ type: "setSpreadTime" }),
  );
});

test("zoomed in, the Autoscroll moves as many more pixels in the same time", async () => {
  fakeTime();
  // At 200 %, a page and its gap are 1216 pixels.
  const { region, user } = vertical({ spreadTime: 10, zoom: 200 });
  await user.click(autoscroll());
  vi.advanceTimersByTime(1000);
  expect(region.scrollTop).toBeCloseTo(300 + 121.6, -1);
});

test("Horizontal, the Autoscroll moves along the row", async () => {
  fakeTime();
  const { region, show, user } = vertical({ spreadTime: 10 });
  await show(
    openScoreView({ scrolling: "horizontal", page: 1, spreadTime: 10 }),
  );
  // The page starts past half the area of empty space, 200 pixels.
  expect(region.scrollLeft).toBe(200);
  const top = region.scrollTop;
  await user.click(autoscroll());
  vi.advanceTimersByTime(1000);
  expect(region.scrollTop).toBe(top);
  expect(region.scrollLeft).toBeGreaterThan(200 + 30);
});

test("scrolling by hand moves the Autoscroll on, after a pause", async () => {
  fakeTime();
  const { region, user } = vertical({ spreadTime: 10 });
  await user.click(autoscroll());
  vi.advanceTimersByTime(500);
  region.scrollTop = 1000;
  await fireEvent.scroll(region);
  vi.advanceTimersByTime(100);
  expect(region.scrollTop).toBe(1000);
  vi.advanceTimersByTime(1050);
  expect(region.scrollTop).toBeCloseTo(1000 + 61.6, -1);
  expect(autoscroll()).toHaveAttribute("aria-pressed", "true");
});

test("the wheel pauses the Autoscroll while it scrolls", async () => {
  fakeTime();
  const { region, user } = vertical({ spreadTime: 10 });
  await user.click(autoscroll());
  vi.advanceTimersByTime(100);
  const before = region.scrollTop;
  wheel(100);
  vi.advanceTimersByTime(100);
  expect(region.scrollTop).toBe(before);
  vi.advanceTimersByTime(1000);
  expect(region.scrollTop).toBeGreaterThan(before + 40);
});

test("the Autoscroll stops at the end, and does not start there", async () => {
  fakeTime();
  // The column is 300 + 7 × 616 − 16 + 300 = 4896 pixels high: it scrolls
  // to 4296, the bottom of the last page at the centre.
  const { region, user, show } = vertical({ page: 6, spreadTime: 1 });
  expect(region.scrollTop).toBe(300 + 3080);
  await user.click(autoscroll());
  vi.advanceTimersByTime(5000);
  flushSync();
  expect(region.scrollTop).toBe(4296);
  expect(autoscroll()).toHaveAttribute("aria-pressed", "false");
  await user.click(autoscroll());
  expect(autoscroll()).toHaveAttribute("aria-pressed", "false");
  await show(openScoreView({ scrolling: "vertical", page: 6, spreadTime: 1 }));
  expect(autoscroll()).toHaveAttribute("aria-pressed", "false");
});

test("Space starts and stops the Autoscroll, except in a field", async () => {
  fakeTime();
  const { user } = vertical();
  await user.keyboard(" ");
  expect(autoscroll()).toHaveAttribute("aria-pressed", "true");
  // A focused button does not click on Space as well.
  autoscroll().focus();
  await user.keyboard(" ");
  expect(autoscroll()).toHaveAttribute("aria-pressed", "false");
  await user.click(
    screen.getByRole("spinbutton", { name: "Seconds per spread" }),
  );
  await user.keyboard(" ");
  expect(autoscroll()).toHaveAttribute("aria-pressed", "false");
});

test("Page by page, Space is left to the focused control", async () => {
  setup();
  expect(await fireEvent.keyDown(document.body, { key: " " })).toBe(true);
  expect(await fireEvent.keyUp(document.body, { key: " " })).toBe(true);
});

test("Page by page, another Score or a step of the History stop the Autoscroll", async () => {
  fakeTime();
  const { act, user, show, rerender } = vertical();
  const start = async () => {
    await user.click(autoscroll());
    expect(autoscroll()).toHaveAttribute("aria-pressed", "true");
  };
  await start();
  await show(openScoreView({ scrolling: "vertical", page: 1 }));
  expect(autoscroll()).toHaveAttribute("aria-pressed", "true");
  await show(openScoreView({ scrolling: "pageByPage", page: 1 }));
  expect(autoscroll()).toHaveAttribute("aria-pressed", "false");
  await show(openScoreView({ scrolling: "vertical", page: 1 }));
  await start();
  await show(openScoreView({ id: 2, scrolling: "vertical", page: 1 }));
  expect(autoscroll()).toHaveAttribute("aria-pressed", "false");
  await start();
  const score = openScoreView({ id: 2, scrolling: "vertical", page: 1 });
  await rerender({ view: { score }, act, walks: 1 });
  expect(autoscroll()).toHaveAttribute("aria-pressed", "false");
});

test("a new Spread time applies at once, from where the Autoscroll is", async () => {
  fakeTime();
  const { region, show, user } = vertical({ spreadTime: 10 });
  await user.click(autoscroll());
  vi.advanceTimersByTime(10000);
  // Past page 1, not told yet: the view still gives page 1.
  const reached = region.scrollTop;
  expect(reached).toBeGreaterThan(600);
  await show(openScoreView({ scrolling: "vertical", page: 1, spreadTime: 5 }));
  vi.advanceTimersByTime(1000);
  expect(region.scrollTop).toBeCloseTo(reached + 123.2, -1);
});

test("while the Autoscroll runs, the seen region is refined and told every 500 ms", async () => {
  fakeTime();
  // 3200 × 4800 CSS pixels a page, 4816 with its gap: 481.6 px/s.
  const { act, container, region, user } = vertical({
    zoom: 800,
    spreadTime: 10,
  });
  await arrive(container);
  await user.click(autoscroll());
  act.mockClear();
  vi.advanceTimersByTime(520);
  flushSync();
  const top = region.scrollTop;
  expect(top).toBeGreaterThan(200);
  expect(act).toHaveBeenLastCalledWith({
    type: "setPlace",
    page: 1,
    place: expect.objectContaining({ x: 0.0625 }),
  });
  const sharp = new URL(asked(container).at(-1)!).searchParams;
  expect(sharp.get("pageWidth")).toBe("3200");
  expect(Number(sharp.get("top"))).toBeGreaterThan(200);
  vi.advanceTimersByTime(500);
  expect(act).toHaveBeenCalledTimes(2);
});
