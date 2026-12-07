import { expect, test } from "vitest";
import {
  type PageSize,
  type Scene,
  type Spreads,
  SHEET_GAP,
  SPREAD_GAP,
  firstOf,
  firstsOf,
  sheetAt,
  zoomOf,
  layOut,
  overlap,
  pagesOf,
  percentOf,
  slotsOf,
} from "./layout";

/** Two portrait pages, then a landscape one, in points. */
const SIZES: PageSize[] = [
  [400, 600],
  [400, 600],
  [600, 400],
];
const AREA = { width: 800, height: 600 };
const ONE: Spreads = { per: 1, music: 1 };
const ODD: Spreads = { per: 2, music: 1 };
const EVEN: Spreads = { per: 2, music: 2 };

function scene(changes: Partial<Scene> = {}): Scene {
  return {
    sizes: SIZES,
    spreads: ONE,
    zoom: "wholePage",
    scrolling: "pageByPage",
    area: AREA,
    ...changes,
  };
}

test("a page smaller than the area is centred in it", () => {
  expect(layOut(scene(), 2)).toEqual({
    content: AREA,
    sheets: [
      {
        first: 2,
        box: { left: 200, top: 0, width: 400, height: 600 },
        pages: [
          { page: 2, box: { left: 200, top: 0, width: 400, height: 600 } },
        ],
      },
    ],
  });
});

test("a page larger than the area sets the content's size", () => {
  const { content, sheets } = layOut(scene({ zoom: 200 }), 1);
  expect(content).toEqual({ width: 800, height: 1200 });
  expect(sheets[0].box).toEqual({ left: 0, top: 0, width: 800, height: 1200 });
  // As wide as the area at Whole page already.
  const area = { width: 600, height: 600 };
  const landscape = layOut(scene({ zoom: "fullWidth", area }), 3);
  expect(landscape.content).toEqual(area);
  expect(landscape.sheets[0].box).toEqual({
    left: 0,
    top: 100,
    width: 600,
    height: 400,
  });
});

test("rounding never makes the content scroll", () => {
  const area = { width: 100.2, height: 300.4 };
  const { content } = layOut(
    scene({ sizes: [[1, 3]], zoom: "fullWidth", area }),
    1,
  );
  expect(content).toEqual(area);
});

test("Full width falls where the page's proportions put it", () => {
  expect(percentOf(scene({ zoom: "fullWidth" }), 1)).toBe(200);
  expect(percentOf(scene({ zoom: "fullWidth" }), 3)).toBe(100);
  expect(percentOf(scene(), 1)).toBe(100);
  expect(percentOf(scene({ zoom: 300 }), 1)).toBe(300);
});

test("Spreads pair the pages as the backend does", () => {
  const firsts = (spreads: Spreads) =>
    [1, 2, 3, 4, 5, 6].map((page) => firstOf(page, spreads));
  expect(firsts(ONE)).toEqual([1, 2, 3, 4, 5, 6]);
  expect(firsts(ODD)).toEqual([1, 1, 3, 3, 5, 5]);
  expect(firsts(EVEN)).toEqual([1, 2, 2, 4, 4, 6]);
  expect(slotsOf(3, 3, ODD)).toEqual([3, null]);
  expect(slotsOf(1, 3, EVEN)).toEqual([null, 1]);
  expect(slotsOf(2, 3, EVEN)).toEqual([2, 3]);
  expect(pagesOf(1, 3, EVEN)).toEqual([1]);
  expect(pagesOf(2, 3, ODD)).toEqual([1, 2]);
});

test("the First page of music starts a Spread, the Cover pages grouped back", () => {
  const firsts = (spreads: Spreads) =>
    [1, 2, 3, 4, 5, 6, 7].map((page) => firstOf(page, spreads));
  expect(firsts({ per: 3, music: 3 })).toEqual([1, 1, 3, 3, 3, 6, 6]);
  expect(firsts({ per: 4, music: 2 })).toEqual([1, 2, 2, 2, 2, 6, 6]);
  expect(slotsOf(1, 7, { per: 4, music: 2 })).toEqual([null, null, null, 1]);
  expect(slotsOf(1, 7, { per: 3, music: 3 })).toEqual([null, 1, 2]);
  expect(slotsOf(6, 7, { per: 3, music: 3 })).toEqual([6, 7, null]);
  expect(firstsOf(7, { per: 3, music: 3 })).toEqual([1, 3, 6]);
});

test("the two pages of a Spread share one scale, top-aligned", () => {
  const area = { width: 1000 + SPREAD_GAP, height: 600 };
  const { content, sheets } = layOut(scene({ spreads: EVEN, area }), 3);
  expect(content).toEqual(area);
  const [sheet] = sheets;
  expect(sheet.first).toBe(2);
  expect(sheet.box).toEqual({
    left: 0,
    top: 0,
    width: area.width,
    height: 600,
  });
  expect(sheet.pages).toEqual([
    { page: 2, box: { left: 0, top: 0, width: 400, height: 600 } },
    {
      page: 3,
      box: { left: 400 + SPREAD_GAP, top: 0, width: 600, height: 400 },
    },
  ]);
  expect(percentOf(scene({ spreads: EVEN, area, zoom: "fullWidth" }), 2)).toBe(
    100,
  );
});

test("a page without its partner keeps its side, the other half empty", () => {
  const area = { width: 800 + SPREAD_GAP, height: 600 };
  const [first] = layOut(scene({ spreads: EVEN, area }), 1).sheets;
  expect(first.box.width).toBe(area.width);
  expect(first.pages).toEqual([
    {
      page: 1,
      box: { left: 400 + SPREAD_GAP, top: 0, width: 400, height: 600 },
    },
  ]);
  const sizes: PageSize[] = SIZES.slice(0, 1);
  const [alone] = layOut(scene({ sizes, spreads: ODD, area }), 1).sheets;
  expect(alone.pages).toEqual([
    { page: 1, box: { left: 0, top: 0, width: 400, height: 600 } },
  ]);
});

test("the overlap of two boxes", () => {
  const view = { left: 100, top: 100, width: 200, height: 100 };
  expect(overlap({ left: 0, top: 150, width: 150, height: 500 }, view)).toEqual(
    { left: 100, top: 150, width: 50, height: 50 },
  );
  expect(overlap({ left: 300, top: 0, width: 10, height: 500 }, view)).toBe(
    null,
  );
  expect(overlap({ left: 0, top: 200, width: 500, height: 10 }, view)).toBe(
    null,
  );
});

test("the first page of every sheet", () => {
  expect(firstsOf(5, ONE)).toEqual([1, 2, 3, 4, 5]);
  expect(firstsOf(5, ODD)).toEqual([1, 3, 5]);
  expect(firstsOf(5, EVEN)).toEqual([1, 2, 4]);
  expect(firstsOf(4, EVEN)).toEqual([1, 2, 4]);
});

test("Vertical stacks every page at one scale, centred across", () => {
  const { content, sheets } = layOut(scene({ scrolling: "vertical" }), 2);
  // The largest page is 600 points high: 1 CSS pixel per point. Half the
  // area's height comes before the first page and after the last.
  const space = 300;
  expect(content).toEqual({
    width: 800,
    height: space + 1600 + 2 * SHEET_GAP + space,
  });
  expect(sheets.map(({ first, box }) => [first, box])).toEqual([
    [1, { left: 200, top: space, width: 400, height: 600 }],
    [2, { left: 200, top: space + 600 + SHEET_GAP, width: 400, height: 600 }],
    [
      3,
      { left: 100, top: space + 1200 + 2 * SHEET_GAP, width: 600, height: 400 },
    ],
  ]);
});

test("a Score that fits the area still scrolls by the empty space", () => {
  const one = scene({ scrolling: "vertical", sizes: [[400, 600]] });
  const { content, sheets } = layOut(one, 1);
  expect(content).toEqual({ width: 800, height: 300 + 600 + 300 });
  expect(sheets[0].box.top).toBe(300);
});

test("Full width fills the width with the widest page, Vertical", () => {
  const area = { width: 600, height: 600 };
  const vertical = scene({ scrolling: "vertical", zoom: "fullWidth", area });
  const { sheets } = layOut(vertical, 1);
  expect(sheets.map(({ box }) => box.width)).toEqual([400, 400, 600]);
  expect(percentOf(vertical, 1)).toBe(100);
  expect(percentOf({ ...vertical, area: AREA }, 1)).toBeCloseTo(133.33);
});

test("Horizontal lays the Spreads side by side, centred down", () => {
  const horizontal = scene({ scrolling: "horizontal", spreads: EVEN });
  const { content, sheets } = layOut(horizontal, 1);
  // The widest Spread is 1000 points and the gap: the scale is under 1.
  const scale = (800 - SPREAD_GAP) / 1000;
  const spread = 800 * scale + SPREAD_GAP;
  expect(sheets.map(({ first }) => first)).toEqual([1, 2]);
  // Half the area's width comes before the first Spread and after the last.
  const space = 400;
  expect(sheets[0].box.left).toBe(space);
  expect(sheets[0].box.width).toBeCloseTo(spread);
  expect(sheets[0].pages[0].box.left).toBeCloseTo(
    space + 400 * scale + SPREAD_GAP,
  );
  expect(sheets[1].box.left).toBeCloseTo(space + spread + SHEET_GAP);
  expect(sheets[1].box.top).toBeCloseTo((600 - 600 * scale) / 2);
  expect(content.width).toBeCloseTo(space + spread + SHEET_GAP + 800 + space);
  expect(content.height).toBe(600);
});

test("Full width shows at Whole page Horizontal", () => {
  const horizontal = scene({ scrolling: "horizontal", zoom: "fullWidth" });
  expect(zoomOf(horizontal)).toBe("wholePage");
  expect(zoomOf({ ...horizontal, scrolling: "vertical" })).toBe("fullWidth");
  expect(percentOf(horizontal, 1)).toBe(100);
  expect(layOut(horizontal, 1).sheets[0].box.height).toBe(600);
});

test("the sheet at a point, or the nearest along the scrolling", () => {
  const vertical = layOut(scene({ scrolling: "vertical" }), 1);
  // Half the area's height, 300, comes before the first page.
  expect(sheetAt(vertical, 0, 0, true).first).toBe(1);
  expect(sheetAt(vertical, 0, 300 + 300, true).first).toBe(1);
  expect(sheetAt(vertical, 0, 300 + 600 + SHEET_GAP / 4, true).first).toBe(1);
  expect(sheetAt(vertical, 0, 300 + 600 + SHEET_GAP, true).first).toBe(2);
  expect(sheetAt(vertical, 0, 5000, true).first).toBe(3);
  const horizontal = layOut(scene({ scrolling: "horizontal" }), 1);
  expect(sheetAt(horizontal, 400 + 500, 0, false).first).toBe(2);
});
