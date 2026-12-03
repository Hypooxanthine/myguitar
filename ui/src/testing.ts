// Test helpers: views as the backend sends them, and a fake backend.
import { vi } from "vitest";
import type { Action, MetronomeView, View } from "./backend";

export function metronomeView(
  changes: Partial<MetronomeView> = {},
): MetronomeView {
  return {
    bpm: 120,
    minBpm: 30,
    maxBpm: 300,
    beats: 4,
    maxBeats: 16,
    beatUnit: 4,
    beatUnits: [4, 8],
    subdivision: "Off",
    volume: 50,
    maxVolume: 100,
    running: false,
    canTap: true,
    currentBeat: null,
    ...changes,
  };
}

export function view(changes: Partial<View> = {}): View {
  return {
    tool: "metronome",
    panelShown: true,
    audioError: null,
    metronome: metronomeView(),
    library: null,
    ...changes,
  };
}

/** A backend that records actions and replies with `reply`, changeable. */
export function fakeBackend(initial: View) {
  const backend = {
    reply: initial as View | Error,
    send: vi.fn(async (_action: Action): Promise<View> => {
      if (backend.reply instanceof Error) throw backend.reply;
      return backend.reply;
    }),
    actions(): Action[] {
      return backend.send.mock.calls.map(([action]) => action);
    },
  };
  return backend;
}
