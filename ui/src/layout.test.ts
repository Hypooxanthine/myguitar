import { expect, test } from "vitest";
import type { PagesShown } from "./backend";
import {
  type PageSize,
  type Scene,
  SPREAD_GAP,
  firstOf,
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
const ONE: PagesShown = { count: "one", left: "odd" };
const ODD: PagesShown = { count: "two", left: "odd" };
const EVEN: PagesShown = { count: "two", left: "even" };

function scene(changes: Partial<Scene> = {}): Scene {
  return {
    sizes: SIZES,
    shown: ONE,
    zoom: "wholePage",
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
  const firsts = (shown: PagesShown) =>
    [1, 2, 3, 4, 5, 6].map((page) => firstOf(page, shown));
  expect(firsts(ONE)).toEqual([1, 2, 3, 4, 5, 6]);
  expect(firsts(ODD)).toEqual([1, 1, 3, 3, 5, 5]);
  expect(firsts(EVEN)).toEqual([1, 2, 2, 4, 4, 6]);
  expect(slotsOf(3, 3, ODD)).toEqual([3, null]);
  expect(slotsOf(1, 3, EVEN)).toEqual([null, 1]);
  expect(slotsOf(2, 3, EVEN)).toEqual([2, 3]);
  expect(pagesOf(1, 3, EVEN)).toEqual([1]);
  expect(pagesOf(2, 3, ODD)).toEqual([1, 2]);
});

test("the two pages of a Spread share one scale, top-aligned", () => {
  const area = { width: 1000 + SPREAD_GAP, height: 600 };
  const { content, sheets } = layOut(scene({ shown: EVEN, area }), 3);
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
  expect(percentOf(scene({ shown: EVEN, area, zoom: "fullWidth" }), 2)).toBe(
    100,
  );
});

test("a page without its partner keeps its side, the other half empty", () => {
  const area = { width: 800 + SPREAD_GAP, height: 600 };
  const [first] = layOut(scene({ shown: EVEN, area }), 1).sheets;
  expect(first.box.width).toBe(area.width);
  expect(first.pages).toEqual([
    {
      page: 1,
      box: { left: 400 + SPREAD_GAP, top: 0, width: 400, height: 600 },
    },
  ]);
  const sizes: PageSize[] = SIZES.slice(0, 1);
  const [alone] = layOut(scene({ sizes, shown: ODD, area }), 1).sheets;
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
