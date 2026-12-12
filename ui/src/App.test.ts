// Drives the application shell: tools panel, errors and refreshing.
import {
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import App from "./App.svelte";
import type { Action, View } from "./backend";
import {
  fakeBackend,
  fakePlatform,
  libraryView,
  metronomeView,
  openScoreView,
  view,
} from "./testing";

async function setup(initial: View) {
  const backend = fakeBackend(initial);
  render(App, { send: backend.send, platform: fakePlatform().platform });
  await screen.findByRole("main");
  return { backend, user: userEvent.setup() };
}

const tools = () => screen.queryByRole("navigation", { name: "Tools" });

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

test("asks the backend for the view on start", async () => {
  const { backend } = await setup(view());
  expect(backend.actions()).toEqual([{ type: "refresh" }]);
});

test("without a tool, the panel invites to choose one", async () => {
  await setup(view({ tool: null }));
  expect(
    screen.getByText("Choose a tool in the side panel."),
  ).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Metronome" })).toBeInTheDocument();
  expect(screen.queryByText("120 BPM")).not.toBeInTheDocument();
  expect(
    screen.queryByRole("button", { name: "Hide tools" }),
  ).not.toBeInTheDocument();
});

test("choosing a tool in the panel opens it", async () => {
  const { backend, user } = await setup(view({ tool: null }));
  backend.reply = view();
  await user.click(screen.getByRole("button", { name: "Metronome" }));
  expect(backend.actions()).toContainEqual({
    type: "chooseTool",
    tool: "metronome",
  });
  expect(await screen.findByText("120 BPM")).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Metronome" })).toHaveAttribute(
    "aria-current",
    "page",
  );
  expect(
    screen.queryByText("Choose a tool in the side panel."),
  ).not.toBeInTheDocument();
});

test("the panel can be hidden and shown again", async () => {
  const { backend, user } = await setup(view());
  backend.reply = view({ panelShown: false });
  await user.click(screen.getByRole("button", { name: "Hide tools" }));
  expect(backend.actions()).toContainEqual({ type: "togglePanel" });
  const show = await screen.findByRole("button", { name: "Show tools" });
  expect(screen.getByText("120 BPM")).toBeInTheDocument();

  backend.reply = view();
  expect(show).toHaveAttribute("aria-expanded", "false");
  await user.click(show);
  await waitFor(() => expect(tools()).not.toHaveClass("rail"));
});

test("the hidden panel still shows the tools, by their icons", async () => {
  const { backend, user } = await setup(view({ panelShown: false }));
  expect(tools()).toHaveClass("rail");
  expect(screen.queryByText("myguitar")).not.toBeInTheDocument();
  const library = screen.getByRole("button", { name: "Library" });
  expect(library).toHaveAttribute("title", "Library");
  expect(screen.getByRole("button", { name: "Metronome" })).toHaveAttribute(
    "aria-current",
    "page",
  );
  await user.click(library);
  expect(backend.actions()).toContainEqual({
    type: "chooseTool",
    tool: "library",
  });
});

test("refreshes the beat while playing, and only then", async () => {
  vi.useFakeTimers();
  const backend = fakeBackend(
    view({ metronome: metronomeView({ running: true, currentBeat: 0 }) }),
  );
  render(App, { send: backend.send, platform: fakePlatform().platform });
  await vi.advanceTimersByTimeAsync(0);
  backend.reply = view({
    metronome: metronomeView({ running: true, currentBeat: 1 }),
  });
  await vi.advanceTimersByTimeAsync(15);
  expect(screen.getByText("Beat 2 of 4")).toBeInTheDocument();

  backend.reply = view();
  await vi.advanceTimersByTimeAsync(15);
  const calls = backend.send.mock.calls.length;
  await vi.advanceTimersByTimeAsync(100);
  expect(backend.send.mock.calls.length).toBe(calls);
  expect(screen.getByText("Stopped")).toBeInTheDocument();
});

test("shows why an action failed, until one succeeds", async () => {
  const { backend, user } = await setup(view());
  backend.reply = new Error("tempo 301 is outside 30–300");
  await user.click(screen.getByRole("button", { name: "+1" }));
  expect(await screen.findByRole("alert")).toHaveTextContent(
    "tempo 301 is outside 30–300",
  );

  backend.reply = view();
  await user.click(screen.getByRole("button", { name: "+1" }));
  await waitFor(() =>
    expect(screen.queryByRole("alert")).not.toBeInTheDocument(),
  );
});

test("an action started before a failure never hides it", async () => {
  // A double click selects twice, then opens: the opening fails before
  // the selections reply.
  const shown = view({ tool: "library", library: libraryView() });
  let release = () => {};
  const late = new Promise<void>((resolve) => (release = resolve));
  const send = vi.fn(async (action: Action) => {
    if (action.type === "select") await late;
    if (action.type === "openScore") throw new Error("Layla is missing");
    return shown;
  });
  render(App, { send, platform: fakePlatform().platform });
  const user = userEvent.setup();
  await user.dblClick(await screen.findByRole("option", { name: "Layla" }));
  expect(await screen.findByRole("alert")).toHaveTextContent(
    "Layla is missing",
  );
  release();
  await waitFor(() => expect(send).toHaveBeenCalledTimes(4));
  await new Promise((resolve) => setTimeout(resolve, 0));
  expect(screen.getByRole("alert")).toHaveTextContent("Layla is missing");
});

test("the library is a tool of its own", async () => {
  const { backend, user } = await setup(view());
  backend.reply = view({ tool: "library", library: libraryView() });
  await user.click(screen.getByRole("button", { name: "Library" }));
  expect(backend.actions()).toContainEqual({
    type: "chooseTool",
    tool: "library",
  });
  expect(
    await screen.findByRole("region", { name: "Library" }),
  ).toBeInTheDocument();
  expect(screen.queryByText("120 BPM")).not.toBeInTheDocument();
});

test("the viewer is a tool of its own", async () => {
  // jsdom measures nothing: the page area never gets a size.
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      disconnect() {}
    },
  );
  const { backend, user } = await setup(view());
  backend.reply = view({
    tool: "viewer",
    viewer: { score: openScoreView() },
  });
  await user.click(screen.getByRole("button", { name: "Viewer" }));
  expect(backend.actions()).toContainEqual({
    type: "chooseTool",
    tool: "viewer",
  });
  const viewer = await screen.findByRole("region", { name: "Viewer" });
  expect(viewer).toHaveTextContent("Layla");
  expect(screen.queryByText("120 BPM")).not.toBeInTheDocument();
});

test("a step of the History stops the Autoscroll", async () => {
  // The page area is 400 × 600 as soon as it is observed.
  vi.stubGlobal(
    "ResizeObserver",
    class {
      constructor(private callback: ResizeObserverCallback) {}
      observe() {
        const entry = {
          contentRect: { width: 400, height: 600 },
        } as ResizeObserverEntry;
        // After the area is set up, as a browser does.
        queueMicrotask(() =>
          this.callback([entry], this as unknown as ResizeObserver),
        );
      }
      disconnect() {}
    },
  );
  const score = openScoreView({ scrolling: "vertical" });
  const { backend, user } = await setup(
    view({ tool: "viewer", viewer: { score } }),
  );
  const autoscroll = await screen.findByRole("button", { name: "Autoscroll" });
  await vi.waitFor(async () => {
    await user.click(autoscroll);
    expect(autoscroll).toHaveAttribute("aria-pressed", "true");
  });
  await user.keyboard("{Alt>}{ArrowLeft}{/Alt}");
  expect(walked(backend)).toContainEqual({ type: "back" });
  expect(autoscroll).toHaveAttribute("aria-pressed", "false");
});

/** The library open, with `files` to pick, and an action that stays under
 * way until `finish` is called. */
async function slowImport(files: string[]) {
  const backend = fakeBackend(
    view({ tool: "library", library: libraryView() }),
  );
  const fake = fakePlatform();
  fake.files = files;
  render(App, { send: backend.send, platform: fake.platform });
  await screen.findByRole("main");
  let finish = () => {};
  backend.pending = new Promise((resolve) => (finish = resolve));
  return { backend, finish, user: userEvent.setup() };
}

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

test("a long import review shows its progress after a short delay", async () => {
  const { backend, finish, user } = await slowImport(["C:/In/a.pdf"]);
  backend.progress = [{ type: "reviewing", done: 1, total: 4 }];
  await user.click(screen.getByRole("button", { name: "Import files" }));
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  const dialog = await screen.findByRole("dialog", { name: "Reviewing files" });
  const bar = within(dialog).getByRole("progressbar", {
    name: "Reviewing files",
  });
  expect(bar).toHaveAttribute("value", "1");
  expect(bar).toHaveAttribute("max", "4");
  expect(within(dialog).getByText("1 / 4 (25%)")).toBeInTheDocument();
  finish();
  await waitFor(() =>
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument(),
  );
});

test("searching folders shows how many PDF files were found", async () => {
  const { backend, finish, user } = await slowImport([]);
  backend.progress = [{ type: "searching", found: 23 }];
  await user.click(screen.getByRole("button", { name: "Hide tools" }));
  const dialog = await screen.findByRole("dialog", {
    name: "Looking for PDF files…",
  });
  expect(within(dialog).getByRole("progressbar")).not.toHaveAttribute("value");
  expect(within(dialog).getByText("23 found")).toBeInTheDocument();
  finish();
});

test("a confirmed import shows the scores imported", async () => {
  const { backend, finish, user } = await slowImport([]);
  backend.progress = [{ type: "importing", done: 0, total: 0 }];
  await user.click(screen.getByRole("button", { name: "Hide tools" }));
  const dialog = await screen.findByRole("dialog", {
    name: "Importing scores",
  });
  expect(within(dialog).getByText("0 / 0 (100%)")).toBeInTheDocument();
  finish();
});

test("a reimport of several scores shows the scores reimported", async () => {
  const { backend, finish, user } = await slowImport([]);
  backend.progress = [{ type: "reimporting", done: 3, total: 4 }];
  await user.click(screen.getByRole("button", { name: "Hide tools" }));
  const dialog = await screen.findByRole("dialog", {
    name: "Reimporting scores",
  });
  expect(within(dialog).getByText("3 / 4 (75%)")).toBeInTheDocument();
  finish();
});

test("the progress blocks the keyboard", async () => {
  const { backend, finish, user } = await slowImport([]);
  backend.progress = [{ type: "importing", done: 1, total: 2 }];
  await user.click(screen.getByRole("button", { name: "Hide tools" }));
  await screen.findByRole("dialog", { name: "Importing scores" });
  const sent = backend.send.mock.calls.length;
  await user.keyboard("{Escape}{Tab}{Enter}");
  expect(backend.send.mock.calls.length).toBe(sent);
  finish();
});

test("a slow action without progress shows nothing", async () => {
  const { finish, user } = await slowImport([]);
  await user.click(screen.getByRole("button", { name: "Hide tools" }));
  await wait(400);
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  finish();
});

test("the beat stops refreshing while an import is under way", async () => {
  const { backend, user } = await slowImport([]);
  backend.reply = view({
    tool: "library",
    library: libraryView(),
    metronome: metronomeView({ running: true }),
  });
  backend.pending = null;
  await user.click(screen.getByRole("button", { name: "Hide tools" }));
  let finish = () => {};
  backend.pending = new Promise<void>((resolve) => (finish = resolve));
  backend.progress = [{ type: "importing", done: 1, total: 2 }];
  await screen.findByRole("dialog", { name: "Importing scores" });
  const sent = backend.send.mock.calls.length;
  await wait(100);
  expect(backend.send.mock.calls.length).toBe(sent);
  finish();
});

/** The actions sent after the first refresh. */
const walked = (backend: ReturnType<typeof fakeBackend>) =>
  backend.actions().slice(1);

test("Alt and the arrows walk the History", async () => {
  const { backend, user } = await setup(view());
  await user.keyboard("{Alt>}{ArrowLeft}{ArrowRight}{/Alt}");
  expect(walked(backend)).toEqual([{ type: "back" }, { type: "forward" }]);
});

test("the mouse's side buttons walk the History, never the WebView's", async () => {
  const { backend } = await setup(view());
  for (const button of [3, 4]) {
    expect(await fireEvent.pointerDown(document.body, { button })).toBe(false);
    expect(await fireEvent.mouseUp(document.body, { button })).toBe(false);
  }
  expect(await fireEvent.mouseUp(document.body, { button: 0 })).toBe(true);
  expect(walked(backend)).toEqual([{ type: "back" }, { type: "forward" }]);
});

test("without a tool, there is no History to walk", async () => {
  const { backend, user } = await setup(view({ tool: null }));
  await user.keyboard("{Alt>}{ArrowLeft}{/Alt}");
  await fireEvent.pointerDown(document.body, { button: 3 });
  expect(walked(backend)).toEqual([]);
});

test("a menu or a dialog keeps the History from walking", async () => {
  const { backend, user } = await setup(
    view({ tool: "library", library: libraryView() }),
  );
  const layla = screen.getByRole("option", { name: "Layla" });
  await fireEvent.contextMenu(layla);
  expect(screen.getByRole("menu")).toBeInTheDocument();
  await user.keyboard("{Alt>}{ArrowLeft}{/Alt}");
  await user.keyboard("{Escape}");
  layla.focus();
  await user.keyboard("{F2}");
  expect(screen.getByRole("dialog")).toBeInTheDocument();
  await user.keyboard("{Alt>}{ArrowLeft}{/Alt}");
  await fireEvent.pointerDown(document.body, { button: 3 });
  expect(walked(backend)).not.toContainEqual({ type: "back" });
});

test("the progress keeps the History from walking", async () => {
  const { backend, finish, user } = await slowImport([]);
  backend.progress = [{ type: "importing", done: 1, total: 2 }];
  await user.click(screen.getByRole("button", { name: "Hide tools" }));
  await screen.findByRole("dialog", { name: "Importing scores" });
  await fireEvent.pointerDown(document.body, { button: 4 });
  expect(backend.actions()).not.toContainEqual({ type: "forward" });
  finish();
});

test("F11 puts the window in full screen or out of it", async () => {
  const fake = fakePlatform();
  render(App, {
    send: fakeBackend(view()).send,
    platform: fake.platform,
  });
  await screen.findByRole("main");
  const event = new KeyboardEvent("keydown", { key: "F11", cancelable: true });
  window.dispatchEvent(event);
  expect(fake.platform.toggleFullscreen).toHaveBeenCalledOnce();
  expect(event.defaultPrevented).toBe(true);
  await fireEvent.keyDown(window, { key: "F11", ctrlKey: true });
  expect(fake.platform.toggleFullscreen).toHaveBeenCalledOnce();
});

test("Escape leaves full screen, unless something else takes it", async () => {
  const fake = fakePlatform();
  render(App, { send: fakeBackend(view()).send, platform: fake.platform });
  await screen.findByRole("main");
  await fireEvent.keyDown(window, { key: "Escape" });
  expect(fake.platform.leaveFullscreen).toHaveBeenCalledOnce();

  const taken = new KeyboardEvent("keydown", {
    key: "Escape",
    cancelable: true,
  });
  taken.preventDefault();
  window.dispatchEvent(taken);
  const field = document.createElement("input");
  document.body.append(field);
  await fireEvent.keyDown(field, { key: "Escape" });
  field.remove();
  const dialog = document.createElement("div");
  dialog.setAttribute("aria-modal", "true");
  document.body.append(dialog);
  await fireEvent.keyDown(window, { key: "Escape" });
  dialog.remove();
  expect(fake.platform.leaveFullscreen).toHaveBeenCalledOnce();
});
