// How a Stroke is drawn: the palette and the Thicknesses of the Pen, where
// its line leaves its page, and the SVG path that draws it.
import type { Color, Place, Thickness } from "./backend";

/** The palette of the Pen, in the order it is offered: each Color's name
 * and how it is drawn, dark enough to read on white paper. */
export const COLORS: [Color, string, string][] = [
  ["blue", "Blue", "#1d4ed8"],
  ["red", "Red", "#dc2626"],
  ["green", "Green", "#15803d"],
  ["orange", "Orange", "#ea580c"],
  ["purple", "Purple", "#7e22ce"],
  ["black", "Black", "#111827"],
];

/** The Thicknesses of the Pen, in the order they are offered: each one's
 * name and its width, in shares of its page's width. */
export const THICKNESSES: [Thickness, string, number][] = [
  ["fine", "Fine", 0.0015],
  ["medium", "Medium", 0.003],
  ["thick", "Thick", 0.006],
];

const PAINTS = Object.fromEntries(
  COLORS.map(([color, , paint]) => [color, paint]),
) as Record<Color, string>;
const SHARES = Object.fromEntries(
  THICKNESSES.map(([thickness, , share]) => [thickness, share]),
) as Record<Thickness, number>;

/** How a Color is drawn. */
export function paint(color: Color): string {
  return PAINTS[color];
}

/** The width of a Stroke on a page `pageWidth` pixels wide, in pixels:
 * never under one, so that a fine line shows on a small page. */
export function widthOf(thickness: Thickness, pageWidth: number): number {
  const share = SHARES[thickness];
  return Math.max(1, Math.round(pageWidth * share * 100) / 100);
}

/** Where the line from `inside`, on the page, to `outside`, off it, crosses
 * the edge of the page: the page is the 0 to 1 square of shares. */
export function edgeBetween(inside: Place, outside: Place): Place {
  let reach = 1;
  for (const axis of ["x", "y"] as const) {
    const from = inside[axis];
    const by = outside[axis] - from;
    if (from + by > 1) reach = Math.min(reach, (1 - from) / by);
    if (from + by < 0) reach = Math.min(reach, -from / by);
  }
  const at = (axis: "x" | "y") =>
    Math.min(
      1,
      Math.max(0, inside[axis] + reach * (outside[axis] - inside[axis])),
    );
  return { x: at("x"), y: at("y") };
}

/** The SVG path through `points`, in pixels: a curve through the middle of
 * each segment, each point bending it, so that the line drawn shows no
 * corners. A single point draws a dot, as a round cap does. */
export function pathThrough(points: readonly Place[]): string {
  const [first, ...rest] = points;
  if (!first) return "";
  const at = ({ x, y }: Place) => `${round(x)} ${round(y)}`;
  if (rest.length < 2) {
    const last = rest[0] ?? first;
    return `M ${at(first)} L ${at(last)}`;
  }
  let path = `M ${at(first)}`;
  for (let i = 0; i < rest.length - 1; i++) {
    const bend = rest[i];
    const next = rest[i + 1];
    const middle = { x: (bend.x + next.x) / 2, y: (bend.y + next.y) / 2 };
    path += ` Q ${at(bend)} ${at(middle)}`;
  }
  return `${path} L ${at(rest[rest.length - 1])}`;
}

/** A hundredth of a pixel: finer would only lengthen the path. */
const round = (pixels: number) => Math.round(pixels * 100) / 100;
