// Where the Viewer places pages, from their sizes in points (ADR 0007).
// Everything is in CSS pixels, in the coordinates of the scrolled content
// of the page area: (0, 0) is its top left corner.

import type { Zoom } from "./backend";

export interface Size {
  width: number;
  height: number;
}

export interface Box {
  left: number;
  top: number;
  width: number;
  height: number;
}

/** A page placed in the content. */
export interface Placed {
  /** From 1. */
  page: number;
  box: Box;
}

/** The pages shown at once, placed in the content. */
export interface Sheet {
  /** The page the backend names it by. */
  first: number;
  box: Box;
  pages: Placed[];
}

export interface Layout {
  /** The size of the content: at least the area. */
  content: Size;
  sheets: Sheet[];
}

/** The sizes of a page in points, `[width, height]`, as the view gives
 * them. */
export type PageSize = [number, number];

/** The size in points of the pages shown with `page`. */
function sheetSize(sizes: PageSize[], page: number): Size {
  const [width, height] = sizes[page - 1];
  return { width, height };
}

/** CSS pixels per point at Whole page and at Full width, for a sheet of
 * `size` in an area of `area`. */
export function scales(
  size: Size,
  area: Size,
): { wholePage: number; fullWidth: number } {
  const fullWidth = area.width / size.width;
  return {
    wholePage: Math.min(fullWidth, area.height / size.height),
    fullWidth,
  };
}

/** CSS pixels per point at `zoom`. */
export function scaleAt(zoom: Zoom, size: Size, area: Size): number {
  const { wholePage, fullWidth } = scales(size, area);
  if (zoom === "wholePage") return wholePage;
  if (zoom === "fullWidth") return fullWidth;
  return (wholePage * zoom) / 100;
}

/** The extent of the content along a side: the area's, unless the pages
 * reach past it by more than rounding. */
function extent(pages: number, area: number): number {
  return pages <= area + 0.5 ? area : pages;
}

/** Lays out the sheet of `page` alone, at `zoom`: centred in the area
 * when smaller, from its top left corner when larger. */
export function layOut(
  sizes: PageSize[],
  page: number,
  zoom: Zoom,
  area: Size,
): Layout {
  const size = sheetSize(sizes, page);
  const scale = scaleAt(zoom, size, area);
  const width = size.width * scale;
  const height = size.height * scale;
  const content = {
    width: extent(width, area.width),
    height: extent(height, area.height),
  };
  const box = {
    left: (content.width - width) / 2,
    top: (content.height - height) / 2,
    width,
    height,
  };
  return { content, sheets: [{ first: page, box, pages: [{ page, box }] }] };
}

/** The Zoom in percent of Whole page; Full width as it falls for the
 * sheet of `page`. */
export function percentOf(
  zoom: Zoom,
  sizes: PageSize[],
  page: number,
  area: Size,
): number {
  if (zoom === "wholePage") return 100;
  if (zoom !== "fullWidth") return zoom;
  const { wholePage, fullWidth } = scales(sheetSize(sizes, page), area);
  return (fullWidth / wholePage) * 100;
}

/** The part of `box` inside `view`, or null if they do not meet. */
export function overlap(box: Box, view: Box): Box | null {
  const left = Math.max(box.left, view.left);
  const top = Math.max(box.top, view.top);
  const right = Math.min(box.left + box.width, view.left + view.width);
  const bottom = Math.min(box.top + box.height, view.top + view.height);
  if (right <= left || bottom <= top) return null;
  return { left, top, width: right - left, height: bottom - top };
}
