// Where the Viewer places pages, from their sizes in points (ADR 0007).
// Everything is in CSS pixels, in the coordinates of the scrolled content
// of the page area: (0, 0) is its top left corner.

import type { PagesShown, Zoom } from "./backend";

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

/** The pages shown at once, a page or a Spread, placed in the content. */
export interface Sheet {
  /** The page the backend names it by: its first. */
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

/** The gap between the two pages of a Spread, in CSS pixels. */
export const SPREAD_GAP = 4;

/** The first page shown with `page`, as the backend counts it. */
export function firstOf(page: number, shown: PagesShown): number {
  if (shown.count === "one") return page;
  if (shown.left === "odd") return page % 2 === 1 ? page : page - 1;
  return page === 1 || page % 2 === 0 ? page : page - 1;
}

/** The pages of the sheet of `first`, from left to right: with Two
 * pages, `null` is the empty half of a page without its partner. */
export function slotsOf(
  first: number,
  pages: number,
  shown: PagesShown,
): (number | null)[] {
  if (shown.count === "one") return [first];
  if (shown.left === "even" && first === 1) return [null, 1];
  return [first, first < pages ? first + 1 : null];
}

/** The pages shown with `page`, without the empty halves. */
export function pagesOf(
  page: number,
  pages: number,
  shown: PagesShown,
): number[] {
  const slots = slotsOf(firstOf(page, shown), pages, shown);
  return slots.filter((slot) => slot !== null);
}

/** A sheet's size in points, and the gaps in it in CSS pixels. */
interface Natural {
  /** The width in points of each slot; an empty half is as wide as the
   * page beside it. */
  widths: number[];
  height: number;
  gap: number;
}

function natural(sizes: PageSize[], slots: (number | null)[]): Natural {
  const present = slots.filter((page) => page !== null);
  const [width] = sizes[present[0] - 1];
  return {
    widths: slots.map((page) => (page === null ? width : sizes[page - 1][0])),
    height: Math.max(...present.map((page) => sizes[page - 1][1])),
    gap: (slots.length - 1) * SPREAD_GAP,
  };
}

function widthOf(sheet: Natural): number {
  return sheet.widths.reduce((sum, width) => sum + width, 0);
}

/** CSS pixels per point at Whole page and at Full width. */
function scales(sheet: Natural, area: Size) {
  const fullWidth = (area.width - sheet.gap) / widthOf(sheet);
  return {
    wholePage: Math.min(fullWidth, area.height / sheet.height),
    fullWidth,
  };
}

/** CSS pixels per point at `zoom`. */
function scaleAt(zoom: Zoom, sheet: Natural, area: Size): number {
  const { wholePage, fullWidth } = scales(sheet, area);
  if (zoom === "wholePage") return wholePage;
  if (zoom === "fullWidth") return fullWidth;
  return (wholePage * zoom) / 100;
}

/** The extent of the content along a side: the area's, unless the pages
 * reach past it by more than rounding. */
function extent(pages: number, area: number): number {
  return pages <= area + 0.5 ? area : pages;
}

/** What a layout needs to know of the Score and the Viewer. */
export interface Scene {
  sizes: PageSize[];
  shown: PagesShown;
  zoom: Zoom;
  area: Size;
}

/** Lays out the sheet of `page` alone: centred in the area when smaller,
 * from its top left corner when larger. Pages are top-aligned. */
export function layOut(scene: Scene, page: number): Layout {
  const { sizes, shown, zoom, area } = scene;
  const first = firstOf(page, shown);
  const slots = slotsOf(first, sizes.length, shown);
  const sheet = natural(sizes, slots);
  const scale = scaleAt(zoom, sheet, area);
  const width = widthOf(sheet) * scale + sheet.gap;
  const height = sheet.height * scale;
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
  const placed: Placed[] = [];
  let left = box.left;
  slots.forEach((slot, index) => {
    const slotWidth = sheet.widths[index] * scale;
    if (slot !== null) {
      const pageHeight = sizes[slot - 1][1] * scale;
      placed.push({
        page: slot,
        box: { left, top: box.top, width: slotWidth, height: pageHeight },
      });
    }
    left += slotWidth + SPREAD_GAP;
  });
  return { content, sheets: [{ first, box, pages: placed }] };
}

/** The Zoom in percent of Whole page; Full width as it falls for the
 * sheet of `page`. */
export function percentOf(scene: Scene, page: number): number {
  const { sizes, shown, zoom, area } = scene;
  if (zoom === "wholePage") return 100;
  if (zoom !== "fullWidth") return zoom;
  const slots = slotsOf(firstOf(page, shown), sizes.length, shown);
  const { wholePage, fullWidth } = scales(natural(sizes, slots), area);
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
