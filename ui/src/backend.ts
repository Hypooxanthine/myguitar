// The link to the Rust backend: what the UI sends and what it shows.
// Mirrors `Action` and `View` in crates/app/src/backend.rs.
import { invoke } from "@tauri-apps/api/core";

export type ToolId = "metronome";
export type Subdivision = "Off" | "Two" | "Three" | "Four";

/** A user gesture. The backend validates every value. */
export type Action =
  | { type: "refresh" }
  | { type: "chooseTool"; tool: ToolId }
  | { type: "togglePanel" }
  | { type: "toggle" }
  | { type: "nudge"; delta: number }
  | { type: "setTempo"; bpm: number }
  | { type: "tap" }
  | { type: "setSignature"; beats: number; unit: number }
  | { type: "setSubdivision"; subdivision: Subdivision }
  | { type: "setVolume"; percent: number };

export interface MetronomeView {
  bpm: number;
  minBpm: number;
  maxBpm: number;
  beats: number;
  maxBeats: number;
  beatUnit: number;
  beatUnits: number[];
  subdivision: Subdivision;
  volume: number;
  maxVolume: number;
  running: boolean;
  canTap: boolean;
  /** Index of the beat being played, from 0, while running. */
  currentBeat: number | null;
}

export interface View {
  tool: ToolId | null;
  panelShown: boolean;
  /** Why there is no sound, if so. */
  audioError: string | null;
  metronome: MetronomeView;
}

/** Applies an action and returns the new view; rejects with a message. */
export type Send = (action: Action) => Promise<View>;

export const send: Send = (action) => invoke<View>("dispatch", { action });
