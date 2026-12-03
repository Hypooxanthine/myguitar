// Drives the application shell: tools panel, errors and refreshing.
import { render, screen, waitFor } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import App from "./App.svelte";
import type { View } from "./backend";
import {
  fakeBackend,
  fakePlatform,
  libraryView,
  metronomeView,
  view,
} from "./testing";

async function setup(initial: View) {
  const backend = fakeBackend(initial);
  render(App, { send: backend.send, platform: fakePlatform().platform });
  await screen.findByRole("main");
  return { backend, user: userEvent.setup() };
}

const tools = () => screen.queryByRole("navigation", { name: "Tools" });

afterEach(() => vi.useRealTimers());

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
  await waitFor(() => expect(tools()).not.toBeInTheDocument());
  expect(screen.getByText("120 BPM")).toBeInTheDocument();

  backend.reply = view();
  const show = screen.getByRole("button", { name: "Show tools" });
  expect(show).toHaveAttribute("aria-expanded", "false");
  await user.click(show);
  await waitFor(() => expect(tools()).toBeInTheDocument());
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
