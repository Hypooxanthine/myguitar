// The link to the Rust backend: what the UI sends and what it shows.
// Mirrors `Action` and `View` in crates/app/src/backend.rs.
import { Channel, invoke } from "@tauri-apps/api/core";

export type ToolId = "metronome" | "library" | "viewer";
export type Order = "title" | "lastOpened";
/** How the tags not selected but carried by shown scores are sorted. */
export type TagOrder = "name" | "scores";
export type Subdivision = "Off" | "Two" | "Three" | "Four";
/** How a click changes the selection: alone, with Ctrl, Shift, or both. */
export type SelectMode = "replace" | "toggle" | "range" | "addRange";

/** A user gesture. The backend validates every value. */
export type Action =
  | { type: "refresh" }
  | { type: "chooseTool"; tool: ToolId }
  | { type: "togglePanel" }
  | { type: "back" }
  | { type: "forward" }
  | { type: "toggle" }
  | { type: "nudge"; delta: number }
  | { type: "setTempo"; bpm: number }
  | { type: "tap" }
  | { type: "setSignature"; beats: number; unit: number }
  | { type: "setSubdivision"; subdivision: Subdivision }
  | { type: "setVolume"; percent: number }
  | { type: "firstPage" }
  | { type: "previousPage" }
  | { type: "nextPage" }
  | { type: "lastPage" }
  | { type: "setZoom"; zoom: Zoom }
  | { type: "setPagesPerSpread"; pagesPerSpread: number }
  | { type: "setFirstPageOfMusic"; page: number }
  | { type: "setScrolling"; scrolling: Scrolling }
  | { type: "setSpreadTime"; spreadTime: number }
  | { type: "setPlace"; page: number; place: Place }
  | { type: "followLink"; page: number; place: Place }
  | { type: "addAnnotation"; page: number; place: Place; text: string }
  | { type: "setAnnotationText"; id: number; text: string }
  | { type: "moveAnnotation"; id: number; place: Place }
  | { type: "removeAnnotation"; id: number }
  | {
      type: "addStroke";
      page: number;
      place: Place;
      points: Place[];
      color: Color;
      thickness: Thickness;
    }
  | { type: "eraseAnnotations"; ids: number[] }
  | { type: "setAnnotationsHidden"; hidden: boolean }
  | { type: "undo" }
  | { type: "redo" }
  | LibraryAction;

/** A library gesture. Score ids come from the view. */
export type LibraryAction =
  | { type: "setSearch"; text: string }
  | { type: "toggleTag"; tag: string }
  | { type: "clearTags" }
  | { type: "setOrder"; order: Order }
  | { type: "setTagOrder"; order: TagOrder }
  | { type: "select"; id: number; mode: SelectMode }
  | { type: "selectAll" }
  | { type: "clearSelection" }
  /** Opens a score in the viewer. */
  | { type: "openScore"; id: number }
  | { type: "openInDefaultApp"; id: number }
  | { type: "revealSource"; id: number }
  | { type: "renameScore"; id: number; title: string }
  | { type: "setScoreTags"; id: number; tags: string[] }
  | { type: "deleteSelected" }
  | { type: "removeAllTagsSelected" }
  | { type: "addTagsSelected"; tags: string[] }
  | { type: "reimportSelected" }
  | { type: "renameTag"; from: string; to: string }
  | { type: "confirmMerge" }
  | { type: "cancelMerge" }
  | { type: "deleteTag"; tag: string }
  | { type: "prepareImport"; paths: string[] }
  | { type: "toggleImportItem"; index: number }
  | { type: "setImportTags"; tags: string[] }
  | { type: "chooseTag"; tag: string; choice: string | null }
  | { type: "acceptSuggestion"; index: number; tag: string; accepted: boolean }
  | { type: "acceptSuggestionForAll"; tag: string }
  | { type: "useImportTitle"; index: number; used: boolean }
  | { type: "useImportTitles" }
  | { type: "setRelevance"; relevance: Relevance }
  | { type: "confirmImport" }
  | { type: "cancelImport" }
  | { type: "dismissNotice" };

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

export interface TagView {
  name: string;
  count: number;
  selected: boolean;
}

/** A piece of a text, marked if the search is found there. */
export interface PartView {
  text: string;
  marked: boolean;
}

export interface ScoreView {
  id: number;
  title: string;
  tags: string[];
  /** The title, cut where the search is found. */
  markedTitle: PartView[];
  /** The tags cut the same way, those where the search is found first. */
  markedTags: PartView[][];
  source: string;
  /** Its stored PDF is gone. */
  missing: boolean;
  selected: boolean;
}

export interface ImportItemView {
  /** The title it will be imported under. */
  title: string;
  /** The title printed in its Score header, when it differs from the file
   * name. */
  suggestedTitle: string | null;
  titleUsed: boolean;
  source: string;
  /** The tags it will get, after the chosen proposals. */
  tags: string[];
  /** Tags read from its Score header, in the order to show them. */
  suggestions: SuggestionView[];
  selected: boolean;
  selectable: boolean;
  /** Why it is not a plain new score, if so. */
  note: string | null;
}

/** What a suggested tag names, when the header tells: a hint only. */
export type Category =
  | "work"
  | "composer"
  | "arranger"
  | "lyricist"
  | "transcriber"
  | "tuning"
  | "capo";

/** A Tag suggestion of an import item. */
export interface SuggestionView {
  tag: string;
  category: Category | null;
  accepted: boolean;
}

/** How many Tag suggestions an import shows: those sure enough. */
export type Relevance = "few" | "balanced" | "many";

/** A tag suggested for some items of an import. */
export interface SuggestedTagView {
  tag: string;
  category: Category | null;
  /** How many items it is suggested for, and how many accepted it. */
  items: number;
  accepted: number;
}

/** A new tag close to other tags; `choice` null keeps it. */
export interface ProposalView {
  tag: string;
  candidates: string[];
  choice: string | null;
}

export interface ImportView {
  items: ImportItemView[];
  extra: string[];
  proposals: ProposalView[];
  suggested: SuggestedTagView[];
  relevance: Relevance;
  /** Whether some item has Tag suggestions, shown or not. */
  hasSuggestions: boolean;
  /** How many items have a Title suggestion, and how many use it. */
  suggestedTitles: number;
  titlesUsed: number;
  selected: number;
  unreadable: number;
}

export interface LibraryView {
  location: string;
  /** Why the library is read-only, if it is. */
  broken: string | null;
  search: string;
  order: Order;
  tagOrder: TagOrder;
  /** Selected first, then by the tag order, then those counting 0. */
  tags: TagView[];
  total: number;
  /** The scores the filter lets through, sorted by the order. */
  scores: ScoreView[];
  notice: string | null;
  merge: { from: string; into: string } | null;
  import: ImportView | null;
}

/** How large the viewer shows a page: Whole page (100 %), Full width, or
 * a larger percentage of Whole page. */
export type Zoom = "wholePage" | "fullWidth" | number;

/** How the viewer moves from one page to the next. */
export type Scrolling = "pageByPage" | "vertical" | "horizontal";

/** The bounds of a Spread time, in whole seconds. */
export const MIN_SPREAD_TIME = 1;
export const MAX_SPREAD_TIME = 600;

/** The most pages a Spread holds. */
export const MAX_PAGES_PER_SPREAD = 4;

/** The most points a Stroke is drawn through, past its start. */
export const MAX_STROKE_POINTS = 20_000;

export interface OpenScoreView {
  id: number;
  title: string;
  /** From 1. */
  page: number;
  /** Null when the PDF cannot be read. */
  pages: number | null;
  /** The size of each page, `[width, height]` in points; empty when the
   * PDF cannot be read. */
  sizes: [number, number][];
  /** Why the PDF cannot be shown, if so. */
  problem: string | null;
  zoom: Zoom;
  /** How many pages are shown side by side, from 1 to 4. */
  pagesPerSpread: number;
  /** The page that starts a Spread, its Cover pages before it; within the
   * pages, if they are known. */
  firstPageOfMusic: number;
  scrolling: Scrolling;
  /** The seconds the Autoscroll takes per Spread, from 1 to 600. */
  spreadTime: number;
  /** Where on the page to show, as shares of it; null is its top. */
  place: Place | null;
  /** The Links between its pages, page by page. */
  links: Link[];
  /** Its Annotations on its pages, in the order they were placed. */
  annotations: AnnotationView[];
  /** Why its Annotations cannot be shown or changed, if so. */
  annotationsProblem: string | null;
  /** Whether its Annotations are hidden. */
  annotationsHidden: boolean;
  /** Whether Undo and Redo have a change of its Annotations to take back
   * or do again. */
  canUndo: boolean;
  canRedo: boolean;
}

/** A mark placed on a page of a Score: a text, for now. */
export type AnnotationView = TextView | StrokeView;

/** A text Annotation. */
export interface TextView {
  id: number;
  /** The page it sits on, from 1. */
  page: number;
  /** Its top left corner, as shares of the page. */
  place: Place;
  kind: "text";
  text: string;
}

/** A Stroke: from its place through its points, as shares of the page. */
export interface StrokeView {
  id: number;
  /** The page it sits on, from 1. */
  page: number;
  place: Place;
  kind: "stroke";
  points: Place[];
  color: Color;
  thickness: Thickness;
}

/** The Color of a Stroke, from the fixed palette of the Pen. */
export type Color = "blue" | "red" | "green" | "orange" | "purple" | "black";

/** The Thickness of a Stroke. */
export type Thickness = "fine" | "medium" | "thick";

/** An area of a page that leads to another place of the same Score. */
export interface Link {
  /** The page it sits on, from 1. */
  page: number;
  /** As shares of the page's width and height, from its top left. */
  area: { left: number; top: number; right: number; bottom: number };
  /** The page it leads to, and the point of it to show at the top left
   * of the view, as shares of the page; null keeps where the view is. */
  to: { page: number; x: number | null; y: number | null };
}

/** A point of a page, as shares of its width and height. */
export interface Place {
  x: number;
  y: number;
}

export interface ViewerView {
  score: OpenScoreView | null;
}

export interface View {
  tool: ToolId | null;
  panelShown: boolean;
  /** Why there is no sound, if so. */
  audioError: string | null;
  metronome: MetronomeView;
  /** Only while the library is open. */
  library: LibraryView | null;
  /** Only while the viewer is open. */
  viewer: ViewerView | null;
}

/** How far a long step of an import or a reimport has gone. */
export type Progress =
  | { type: "searching"; found: number }
  | { type: "reviewing"; done: number; total: number }
  | { type: "importing"; done: number; total: number }
  | { type: "reimporting"; done: number; total: number };

/** Applies an action and returns the new view; rejects with a message.
 * A long action calls `onProgress` as it goes. */
export type Send = (
  action: Action,
  onProgress?: (progress: Progress) => void,
) => Promise<View>;

export const send: Send = (action, onProgress) => {
  const progress = new Channel<Progress>();
  if (onProgress) progress.onmessage = onProgress;
  return invoke<View>("dispatch", { action, progress });
};
