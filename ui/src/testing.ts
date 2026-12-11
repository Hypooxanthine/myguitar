// Test helpers: views as the backend sends them, and a fake backend.
import { vi } from "vitest";
import type {
  Action,
  ImportView,
  LibraryView,
  MetronomeView,
  OpenScoreView,
  Progress,
  ScoreView,
  View,
} from "./backend";
import type { Drag, Platform } from "./platform";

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

export function score(changes: Partial<ScoreView> = {}): ScoreView {
  const base = {
    id: 1,
    title: "Layla",
    tags: ["Blues", "Clapton"],
    source: "C:\\Scores\\Layla.pdf",
    missing: false,
    selected: false,
    ...changes,
  };
  // Nothing marked, as without a search.
  return {
    markedTitle: [{ text: base.title, marked: false }],
    markedTags: base.tags.map((tag) => [{ text: tag, marked: false }]),
    ...base,
  };
}

export function libraryView(changes: Partial<LibraryView> = {}): LibraryView {
  return {
    location: "C:\\Users\\me\\Documents\\myguitar\\Library",
    broken: null,
    search: "",
    order: "title",
    tagOrder: "name",
    tags: [
      { name: "Blues", count: 1, selected: false },
      { name: "Clapton", count: 2, selected: false },
      { name: "Folk", count: 1, selected: false },
    ],
    total: 2,
    scores: [
      score(),
      score({ id: 2, title: "Tears in Heaven", tags: ["Clapton", "Folk"] }),
    ],
    notice: null,
    merge: null,
    import: null,
    ...changes,
  };
}

export function importView(changes: Partial<ImportView> = {}): ImportView {
  return {
    items: [
      {
        title: "Wonderful Tonight",
        suggestedTitle: null,
        titleUsed: false,
        source: "C:\\In\\Clapton\\Wonderful Tonight.pdf",
        tags: ["Clapton"],
        suggestions: [],
        selected: true,
        selectable: true,
        note: null,
      },
      {
        title: "Layla",
        suggestedTitle: null,
        titleUsed: false,
        source: "C:\\In\\Layla.pdf",
        tags: [],
        suggestions: [],
        selected: false,
        selectable: false,
        note: "Duplicate of “Layla”",
      },
    ],
    extra: [],
    proposals: [],
    suggested: [],
    relevance: "balanced",
    hasSuggestions: false,
    suggestedTitles: 0,
    titlesUsed: 0,
    selected: 1,
    unreadable: 0,
    ...changes,
  };
}

/** A desktop whose pickers return what the test sets, and whose drags the
 * test triggers. */
export function fakePlatform() {
  const fake = {
    files: [] as string[],
    folders: [] as string[],
    /** Sends a drag to the UI, once it listens. */
    drag: (_: Drag): void => {},
    stopped: false,
  };
  const platform: Platform = {
    pickFiles: vi.fn(async () => fake.files),
    pickFolders: vi.fn(async () => fake.folders),
    onDrag: vi.fn(async (handler: (drag: Drag) => void) => {
      fake.drag = handler;
      return () => {
        fake.stopped = true;
      };
    }),
    toggleFullscreen: vi.fn(async () => {}),
    leaveFullscreen: vi.fn(async () => {}),
  };
  return Object.assign(fake, { platform });
}

/** Layla, page 3 of 7. */
export function openScoreView(
  changes: Partial<OpenScoreView> = {},
): OpenScoreView {
  return {
    id: 1,
    title: "Layla",
    page: 3,
    pages: 7,
    // Pages 1.5 times as high as wide.
    sizes: Array.from({ length: 7 }, () => [400, 600]),
    problem: null,
    zoom: "wholePage",
    pagesPerSpread: 1,
    firstPageOfMusic: 1,
    scrolling: "pageByPage",
    spreadTime: 60,
    place: null,
    links: [],
    annotations: [],
    annotationsProblem: null,
    annotationsHidden: false,
    canUndo: false,
    canRedo: false,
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
    viewer: null,
    ...changes,
  };
}

/** A backend that records actions and replies with `reply`, changeable.
 * Each action first reports `progress`, then waits for `pending` if set. */
export function fakeBackend(initial: View) {
  const backend = {
    reply: initial as View | Error,
    progress: [] as Progress[],
    pending: null as Promise<void> | null,
    send: vi.fn(
      async (
        _action: Action,
        onProgress?: (progress: Progress) => void,
      ): Promise<View> => {
        backend.progress.forEach((step) => onProgress?.(step));
        if (backend.pending) await backend.pending;
        if (backend.reply instanceof Error) throw backend.reply;
        return backend.reply;
      },
    ),
    actions(): Action[] {
      return backend.send.mock.calls.map(([action]) => action);
    },
  };
  return backend;
}
