// The Viewer's icons: SVG paths on a 24 × 24 grid, drawn as lines in the
// colour of the text, or filled for those in `FILLED`.

export const ICONS = {
  wholePage: "M3 8V3h5M16 3h5v5M21 16v5h-5M8 21H3v-5M9 7h6v10H9z",
  fullWidth: "M3 5v14M21 5v14M7 12h10M10 9l-3 3 3 3M14 9l3 3-3 3",
  // One page and the arrows that turn it.
  pageByPage: "M7 2h10v13H7zM9 18l-3 2.5L9 23M15 18l3 2.5-3 2.5",
  // Pages in a column, the one above cut by the edge, and a downward arrow.
  vertical: "M3 2v5h10V2M3 10h10v12H3zM19 4v14M16 15l3 3 3-3",
  // Pages in a row, the one on the left cut by the edge, and an arrow on.
  horizontal: "M2 3h5v11H2M10 3h10v11H10zM4 19h14M15 16l3 3-3 3",
  minus: "M5 12h14",
  plus: "M5 12h14M12 5v14",
  play: "M8 5v14l11-7z",
  pause: "M7 5h4v14H7zM13 5h4v14h-4z",
  annotate: "M4 20h4L19 9l-4-4L4 16zM14 6l4 4",
  eye: "M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12zM12 9a3 3 0 1 0 0 6 3 3 0 1 0 0-6z",
  eyeOff:
    "M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12zM12 9a3 3 0 1 0 0 6 3 3 0 1 0 0-6zM3 3l18 18",
  text: "M5 7V4h14v3M12 4v16M9 20h6",
  pen: "M12 19l7-7 3 3-7 7zM18 13l-1.5-7.5L2 2l3.5 14.5L13 18zM2 2l7.6 7.6",
  eraser: "M3 16l9-9 6 6-6 6H6zM8 11l6 6M14 19h7",
  undo: "M9 14L4 9l5-5M4 9h11a5 5 0 0 1 0 10h-3",
  redo: "M15 14l5-5-5-5M20 9H9a5 5 0 0 0 0 10h3",
  firstPage: "M17 6l-6 6 6 6M7 6v12",
  previousPage: "M15 6l-6 6 6 6",
  nextPage: "M9 6l6 6-6 6",
  lastPage: "M7 6l6 6-6 6M17 6v12",
} as const;

export type IconName = keyof typeof ICONS;

export const FILLED: ReadonlySet<IconName> = new Set(["play", "pause"]);
