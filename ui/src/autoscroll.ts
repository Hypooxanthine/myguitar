// The Autoscroll: how far the Viewer moves by itself in a given time, one
// Spread every Spread time, whatever the size of each Spread at the Zoom.

import type { Layout, Size } from "./layout";

/** The continuous Scrollings, the only ones the Autoscroll runs in. */
export type Direction = "vertical" | "horizontal";

/** The farthest the area scrolls along `direction`. */
export function end(layout: Layout, direction: Direction, area: Size): number {
  return direction === "vertical"
    ? Math.max(0, layout.content.height - area.height)
    : Math.max(0, layout.content.width - area.width);
}

/** Where each sheet starts along `direction`, and where the last ends. */
function bounds(layout: Layout, direction: Direction): number[] {
  const starts = layout.sheets.map(({ box }) =>
    direction === "vertical" ? box.top : box.left,
  );
  const last = layout.sheets.at(-1)!.box;
  starts.push(
    direction === "vertical" ? last.top + last.height : last.left + last.width,
  );
  return starts;
}

/** The scroll offset along `direction` after `seconds` of Autoscroll from
 * `from`, at `spreadTime` seconds per Spread. The Spread at the centre of
 * the area, with the gap after it, sets the speed: each crosses the centre
 * in one Spread time, so a long step changes speed at each Spread it
 * crosses. It stops at the end of the content. */
export function glide(
  layout: Layout,
  direction: Direction,
  area: Size,
  from: number,
  seconds: number,
  spreadTime: number,
): number {
  const limit = end(layout, direction, area);
  if (layout.sheets.length === 0) return Math.min(from, limit);
  const half = (direction === "vertical" ? area.height : area.width) / 2;
  const edges = bounds(layout, direction);
  let centre = from + half;
  let left = seconds;
  // Before the first sheet, it moves at the first one's speed.
  let index = 0;
  while (index < edges.length - 1 && edges[index + 1] <= centre) index += 1;
  while (left > 0 && centre - half < limit) {
    const last = Math.min(index, edges.length - 2);
    const speed = (edges[last + 1] - edges[last]) / spreadTime;
    const next = index < edges.length - 2 ? edges[index + 1] : Infinity;
    const reach = (next - centre) / speed;
    if (reach >= left) {
      centre += speed * left;
      left = 0;
    } else {
      centre = next;
      left -= reach;
      index += 1;
    }
  }
  return Math.min(centre - half, limit);
}
