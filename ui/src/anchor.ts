// Keeping a point of a page in place while its size changes, as a zoom
// around the cursor or the centre of the view does.

import type { Box } from "./layout";

/** A point of the window, in CSS pixels, and the share of the page's
 * width and height under it. */
export interface Anchor {
  x: number;
  y: number;
  fx: number;
  fy: number;
}

/** The share of the page under the point (x, y). */
export function anchorAt(page: Box, x: number, y: number): Anchor {
  const share = (offset: number, size: number) =>
    size > 0 ? offset / size : 0;
  return {
    x,
    y,
    fx: share(x - page.left, page.width),
    fy: share(y - page.top, page.height),
  };
}

/** How far to scroll so that the page, now at `page`, has the anchored
 * share under the anchor's point again. */
export function scrollToKeep(
  page: Box,
  anchor: Anchor,
): { left: number; top: number } {
  return {
    left: page.left + anchor.fx * page.width - anchor.x,
    top: page.top + anchor.fy * page.height - anchor.y,
  };
}
