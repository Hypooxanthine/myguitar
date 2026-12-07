// Where the Viewer places pages, from their sizes in points (ADR 0007).
// Everything is in CSS pixels, in the coordinates of the scrolled content
// of the page area: (0, 0) is its top left corner.

import type { Scrolling, Zoom } from "./backend";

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

/** The gap between two pages of a Spread, in CSS pixels. */
export const SPREAD_GAP = 4;

/** How the pages make Spreads: `per` side by side, the First page of
 * music `music` starting one, the Cover pages grouped back from it. */
export interface Spreads {
  per: number;
  music: number;
}

/** Where the Spread of `page` starts: before page 1 for a first Spread
 * that lacks pages, as the backend counts it. */
function startOf(page: number, spreads: Spreads): number {
  const { per, music } = spreads;
  return music + Math.floor((page - music) / per) * per;
}

/** The first page shown with `page`, as the backend counts it. */
export function firstOf(page: number, spreads: Spreads): number {
  return Math.max(1, startOf(page, spreads));
}

/** The pages of the sheet of `first`, from left to right: `null` is the
 * empty place of a page a Spread lacks. */
export function slotsOf(
  first: number,
  pages: number,
  spreads: Spreads,
): (number | null)[] {
  const start = startOf(first, spreads);
  return Array.from({ length: spreads.per }, (_, index) => {
    const page = start + index;
    return page >= 1 && page <= pages ? page : null;
  });
}

/** The pages shown with `page`, without the empty places. */
export function pagesOf(
  page: number,
  pages: number,
  spreads: Spreads,
): number[] {
  const slots = slotsOf(firstOf(page, spreads), pages, spreads);
  return slots.filter((slot) => slot !== null);
}

/** A sheet's size in points, and the gaps in it in CSS pixels. */
interface Natural {
  /** The width in points of each slot; an empty place is as wide as the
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

/** The extent of a sheet, or the largest of all: width and height in
 * points, gaps in CSS pixels. */
interface Bounds {
  width: number;
  height: number;
  gap: number;
}

function boundsOf(sheet: Natural): Bounds {
  return { width: widthOf(sheet), height: sheet.height, gap: sheet.gap };
}

/** CSS pixels per point at Whole page and at Full width. */
function scales(bounds: Bounds, area: Size) {
  const fullWidth = (area.width - bounds.gap) / bounds.width;
  return {
    wholePage: Math.min(fullWidth, area.height / bounds.height),
    fullWidth,
  };
}

/** CSS pixels per point at `zoom`. Full width does not apply Horizontal:
 * it shows at Whole page. */
function scaleAt(scene: Scene, bounds: Bounds): number {
  const { wholePage, fullWidth } = scales(bounds, scene.area);
  const zoom = zoomOf(scene);
  if (zoom === "wholePage") return wholePage;
  if (zoom === "fullWidth") return fullWidth;
  return (wholePage * zoom) / 100;
}

/** The Zoom the pages show at: Full width shows at Whole page
 * Horizontal. */
export function zoomOf({
  zoom,
  scrolling,
}: Pick<Scene, "zoom" | "scrolling">): Zoom {
  return zoom === "fullWidth" && scrolling === "horizontal"
    ? "wholePage"
    : zoom;
}

/** The extent of the content along a side: the area's, unless the pages
 * reach past it by more than rounding. */
function extent(pages: number, area: number): number {
  return pages <= area + 0.5 ? area : pages;
}

/** What a layout needs to know of the Score and the Viewer. */
export interface Scene {
  sizes: PageSize[];
  spreads: Spreads;
  zoom: Zoom;
  scrolling: Scrolling;
  area: Size;
}

/** The first page of every sheet, in order. */
export function firstsOf(pages: number, spreads: Spreads): number[] {
  const firsts: number[] = [];
  for (let first = 1; first <= pages;) {
    firsts.push(first);
    first += pagesOf(first, pages, spreads).length;
  }
  return firsts;
}

/** Places the pages of a sheet, top-aligned, from its top left corner. */
function place(
  sizes: PageSize[],
  slots: (number | null)[],
  sheet: Natural,
  scale: number,
  box: Box,
): Placed[] {
  const placed: Placed[] = [];
  let left = box.left;
  slots.forEach((slot, index) => {
    const width = sheet.widths[index] * scale;
    if (slot !== null) {
      const height = sizes[slot - 1][1] * scale;
      placed.push({ page: slot, box: { left, top: box.top, width, height } });
    }
    left += width + SPREAD_GAP;
  });
  return placed;
}

/** Lays out the sheet of `page` alone Page by page: centred in the area
 * when smaller, from its top left corner when larger. Continuously, lays
 * out every sheet in a column or a row at one scale, the largest sheet's,
 * each centred across, with half the area of empty space before the first
 * and after the last, so that the Autoscroll can bring them to the centre.
 * Pages are top-aligned in their sheet. */
export function layOut(scene: Scene, page: number): Layout {
  const { sizes, spreads, area } = scene;
  if (scene.scrolling !== "pageByPage") return layOutAll(scene);
  const first = firstOf(page, spreads);
  const slots = slotsOf(first, sizes.length, spreads);
  const sheet = natural(sizes, slots);
  const scale = scaleAt(scene, boundsOf(sheet));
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
  const pages = place(sizes, slots, sheet, scale, box);
  return { content, sheets: [{ first, box, pages }] };
}

/** The gap between two sheets, continuously, in CSS pixels: wider than
 * the gap within a Spread. */
export const SHEET_GAP = 16;

/** Every sheet's slots and size in points. */
function sheetsOf(scene: Scene) {
  const { sizes, spreads } = scene;
  return firstsOf(sizes.length, spreads).map((first) => {
    const slots = slotsOf(first, sizes.length, spreads);
    return { first, slots, natural: natural(sizes, slots) };
  });
}

/** The largest width, height and gap of the sheets. */
function largest(sheets: { natural: Natural }[]): Bounds {
  const all = sheets.map(({ natural }) => boundsOf(natural));
  return {
    width: Math.max(...all.map(({ width }) => width)),
    height: Math.max(...all.map(({ height }) => height)),
    gap: Math.max(...all.map(({ gap }) => gap)),
  };
}

function layOutAll(scene: Scene): Layout {
  const { sizes, area } = scene;
  const vertical = scene.scrolling === "vertical";
  const sheets = sheetsOf(scene);
  const scale = scaleAt(scene, largest(sheets));
  const extents = sheets.map(({ natural }) => ({
    width: widthOf(natural) * scale + natural.gap,
    height: natural.height * scale,
  }));
  const along = (size: Size) => (vertical ? size.height : size.width);
  const across = (size: Size) => (vertical ? size.width : size.height);
  const space = along(area) / 2;
  const length =
    space +
    extents.reduce((sum, size) => sum + along(size), 0) +
    SHEET_GAP * (extents.length - 1) +
    space;
  const breadth = Math.max(...extents.map(across));
  const content = vertical
    ? {
        width: extent(breadth, area.width),
        height: extent(length, area.height),
      }
    : {
        width: extent(length, area.width),
        height: extent(breadth, area.height),
      };
  let start = space;
  const placed = sheets.map(({ first, slots, natural }, index) => {
    const size = extents[index];
    const side = (across(content) - across(size)) / 2;
    const box = vertical
      ? { left: side, top: start, ...size }
      : { left: start, top: side, ...size };
    start += along(size) + SHEET_GAP;
    return { first, box, pages: place(sizes, slots, natural, scale, box) };
  });
  return { content, sheets: placed };
}

/** The Zoom in percent of Whole page; Full width as it falls for the
 * sheet of `page`, or for the largest sheet continuously. */
export function percentOf(scene: Scene, page: number): number {
  const { sizes, spreads, area } = scene;
  const zoom = zoomOf(scene);
  if (zoom === "wholePage") return 100;
  if (zoom !== "fullWidth") return zoom;
  const bounds =
    scene.scrolling === "pageByPage"
      ? boundsOf(
          natural(
            sizes,
            slotsOf(firstOf(page, spreads), sizes.length, spreads),
          ),
        )
      : largest(sheetsOf(scene));
  const { wholePage, fullWidth } = scales(bounds, area);
  return (fullWidth / wholePage) * 100;
}

/** The sheet at the point (`x`, `y`) of the content, or the nearest along
 * the scrolling. */
export function sheetAt(
  layout: Layout,
  x: number,
  y: number,
  vertical: boolean,
): Sheet {
  const distance = ({ box }: Sheet) => {
    const [start, length, at] = vertical
      ? [box.top, box.height, y]
      : [box.left, box.width, x];
    return Math.max(0, start - at, at - start - length);
  };
  return layout.sheets.reduce((best, sheet) =>
    distance(sheet) < distance(best) ? sheet : best,
  );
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
