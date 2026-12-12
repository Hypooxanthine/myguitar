// Drives the metronome as a user would: by accessible names, clicks and keys.
import { fireEvent, render, screen } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, test, vi } from "vitest";
import Metronome from "./Metronome.svelte";
import type { MetronomeView } from "./backend";
import { metronomeView } from "./testing";

function setup(
  changes: Partial<MetronomeView> = {},
  audioError: string | null = null,
) {
  const act = vi.fn();
  // Fake timers, when a test uses them, must also drive user-event.
  const user = userEvent.setup(
    vi.isFakeTimers() ? { advanceTimers: vi.advanceTimersByTime } : {},
  );
  const result = render(Metronome, {
    view: metronomeView(changes),
    audioError,
    act,
  });
  return { act, user, ...result };
}

const button = (name: string) => screen.getByRole("button", { name });

afterEach(() => vi.useRealTimers());

test("shows the tempo with accessible controls", () => {
  setup();
  expect(
    screen.getByRole("heading", { name: "Metronome" }),
  ).toBeInTheDocument();
  expect(screen.getByText("120 BPM")).toBeInTheDocument();
  expect(button("Start")).toBeInTheDocument();
  expect(screen.getByText("Stopped")).toBeInTheDocument();
  expect(screen.getByRole("slider", { name: "Tempo" })).toHaveValue("120");
  expect(screen.getByRole("slider", { name: "Volume" })).toHaveAttribute(
    "aria-valuetext",
    "50%",
  );
});

test("tempo buttons nudge the tempo", async () => {
  const { act, user } = setup();
  for (const [name, delta] of [
    ["+5", 5],
    ["-1", -1],
    ["-5", -5],
    ["+1", 1],
  ] as const) {
    await user.click(button(name));
    expect(act).toHaveBeenLastCalledWith({ type: "nudge", delta });
  }
});

test("the tempo slider sets the tempo", async () => {
  const { act } = setup();
  await fireEvent.input(screen.getByRole("slider", { name: "Tempo" }), {
    target: { value: "92" },
  });
  expect(act).toHaveBeenCalledWith({ type: "setTempo", bpm: 92 });
});

test("the start button toggles playback and names the next step", async () => {
  const { act, user, rerender } = setup();
  await user.click(button("Start"));
  expect(act).toHaveBeenCalledWith({ type: "toggle" });
  await rerender({ view: metronomeView({ running: true, canTap: false }) });
  expect(button("Stop")).toBeInTheDocument();
});

test("tap is disabled while running, with an explanation", async () => {
  const { act, user, rerender } = setup();
  await user.click(button("Tap"));
  expect(act).toHaveBeenCalledWith({ type: "tap" });
  expect(button("Tap")).toHaveAttribute("title", "Tap the tempo (T)");

  await rerender({ view: metronomeView({ running: true, canTap: false }) });
  expect(button("Tap")).toBeDisabled();
  expect(button("Tap")).toHaveAttribute(
    "title",
    "Stop the metronome to tap the tempo",
  );
});

test("subdivision buttons select the subdivision and show it", async () => {
  const { act, user } = setup({ subdivision: "Three" });
  expect(button("×3")).toHaveAttribute("aria-pressed", "true");
  expect(button("None")).toHaveAttribute("aria-pressed", "false");
  await user.click(button("×2"));
  expect(act).toHaveBeenCalledWith({
    type: "setSubdivision",
    subdivision: "Two",
  });
});

test("the time signature is chosen from lists", async () => {
  const { act, user } = setup();
  await user.selectOptions(
    screen.getByRole("combobox", { name: "Beats per bar" }),
    "7",
  );
  expect(act).toHaveBeenLastCalledWith({
    type: "setSignature",
    beats: 7,
    unit: 4,
  });
  await user.selectOptions(
    screen.getByRole("combobox", { name: "Beat unit" }),
    "8",
  );
  expect(act).toHaveBeenLastCalledWith({
    type: "setSignature",
    beats: 4,
    unit: 8,
  });
  expect(screen.getAllByRole("option")).toHaveLength(16 + 2);
});

test("the volume slider sets the volume", async () => {
  const { act } = setup();
  await fireEvent.input(screen.getByRole("slider", { name: "Volume" }), {
    target: { value: "30" },
  });
  expect(act).toHaveBeenCalledWith({ type: "setVolume", percent: 30 });
});

describe("the mouse wheel over a slider", () => {
  const slider = (name: string) => screen.getByRole("slider", { name });

  test("moves the tempo one step per notch, up raises", async () => {
    const { act } = setup();
    const notch = await fireEvent.wheel(slider("Tempo"), { deltaY: -100 });
    expect(act).toHaveBeenLastCalledWith({ type: "setTempo", bpm: 121 });
    // The page does not scroll under the pointer.
    expect(notch).toBe(false);
    await fireEvent.wheel(slider("Tempo"), { deltaY: 100 });
    expect(act).toHaveBeenLastCalledWith({ type: "setTempo", bpm: 120 });
  });

  test("moves the volume one step per notch, down lowers", async () => {
    const { act } = setup();
    await fireEvent.wheel(slider("Volume"), { deltaY: 100 });
    expect(act).toHaveBeenLastCalledWith({ type: "setVolume", percent: 49 });
  });

  test("does nothing past a bound, still without scrolling", async () => {
    const { act } = setup({ bpm: 300, volume: 0 });
    expect(await fireEvent.wheel(slider("Tempo"), { deltaY: -100 })).toBe(
      false,
    );
    await fireEvent.wheel(slider("Volume"), { deltaY: 100 });
    expect(act).not.toHaveBeenCalled();
  });

  test("ignores a sideways scroll", async () => {
    const { act } = setup();
    expect(await fireEvent.wheel(slider("Tempo"), { deltaX: 100 })).toBe(true);
    expect(act).not.toHaveBeenCalled();
  });
});

test("shows the beat being played", () => {
  setup({ running: true, canTap: false, beats: 3, currentBeat: 2 });
  expect(screen.getByText("Beat 3 of 3")).toBeInTheDocument();
  const dots = screen.getAllByTestId("beat-dot");
  expect(dots).toHaveLength(3);
  expect(dots.map((dot) => dot.classList.contains("lit"))).toEqual([
    false,
    false,
    true,
  ]);
});

test("reports a missing audio output", () => {
  setup({}, "no audio output device found");
  expect(screen.getByRole("alert")).toHaveTextContent(
    "Sound unavailable: no audio output device found",
  );
});

describe("keyboard shortcuts", () => {
  test("drive the metronome", async () => {
    const { act, user } = setup();
    await user.keyboard("{ArrowUp}{ArrowLeft}{Shift>}{ArrowRight}{/Shift}{t} ");
    expect(act.mock.calls.map(([action]) => action)).toEqual([
      { type: "nudge", delta: 1 },
      { type: "nudge", delta: -1 },
      { type: "nudge", delta: 5 },
      { type: "tap" },
      { type: "toggle" },
    ]);
  });

  test("press their button briefly, and only that one", async () => {
    vi.useFakeTimers();
    const { user } = setup();
    await user.keyboard("{Shift>}{ArrowUp}{/Shift}");
    expect(button("+5")).toHaveClass("pressed");
    expect(button("+1")).not.toHaveClass("pressed");
    expect(button("Start")).not.toHaveClass("pressed");
    await vi.advanceTimersByTimeAsync(100);
    await user.keyboard("{Shift>}{ArrowUp}{/Shift}");
    await vi.advanceTimersByTimeAsync(100);
    expect(button("+5")).toHaveClass("pressed");
    await vi.advanceTimersByTimeAsync(100);
    expect(button("+5")).not.toHaveClass("pressed");
  });

  test("a disabled button ignores its shortcut", async () => {
    const { act, user } = setup({ running: true, canTap: false });
    await user.keyboard("t");
    expect(act).not.toHaveBeenCalled();
    expect(button("Tap")).not.toHaveClass("pressed");
  });

  test("Space on a focused button toggles once", async () => {
    const { act, user } = setup();
    button("+1").focus();
    await user.keyboard(" ");
    expect(act.mock.calls).toEqual([[{ type: "toggle" }]]);
  });

  test("leave keys to the focused list or slider", async () => {
    const { act, user } = setup();
    screen.getByRole("combobox", { name: "Beats per bar" }).focus();
    await user.keyboard(" {ArrowUp}");
    screen.getByRole("slider", { name: "Volume" }).focus();
    await user.keyboard("{ArrowUp}");
    expect(act.mock.calls.flat().filter((a) => a.type !== "setVolume")).toEqual(
      [],
    );
  });

  test("are not handled twice", async () => {
    const { act } = setup();
    const event = new KeyboardEvent("keydown", { key: " ", cancelable: true });
    event.preventDefault();
    window.dispatchEvent(event);
    expect(act).not.toHaveBeenCalled();
  });
});
