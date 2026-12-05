import { expect, test } from "vitest";
import { type PageSize, layOut, overlap, percentOf, scaleAt } from "./layout";

/** Two portrait pages, then a landscape one, in points. */
const SIZES: PageSize[] = [
  [400, 600],
  [400, 600],
  [600, 400],
];
const AREA = { width: 800, height: 600 };

test("Whole page fits the page in the area, Full width fills its width", () => {
  const page = { width: 400, height: 600 };
  expect(scaleAt("wholePage", page, AREA)).toBe(1);
  expect(scaleAt("fullWidth", page, AREA)).toBe(2);
  expect(scaleAt(150, page, AREA)).toBe(1.5);
});

test("a page smaller than the area is centred in it", () => {
  expect(layOut(SIZES, 2, "wholePage", AREA)).toEqual({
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
  const { content, sheets } = layOut(SIZES, 1, 200, AREA);
  expect(content).toEqual({ width: 800, height: 1200 });
  expect(sheets[0].box).toEqual({ left: 0, top: 0, width: 800, height: 1200 });
  // As wide as the area at Whole page already.
  const landscape = layOut(SIZES, 3, "fullWidth", { width: 600, height: 600 });
  expect(landscape.content).toEqual({ width: 600, height: 600 });
  expect(landscape.sheets[0].box).toEqual({
    left: 0,
    top: 100,
    width: 600,
    height: 400,
  });
});

test("rounding never makes the content scroll", () => {
  const { content } = layOut([[1, 3]], 1, "fullWidth", {
    width: 100.2,
    height: 300.4,
  });
  expect(content).toEqual({ width: 100.2, height: 300.4 });
});

test("Full width falls where the page's proportions put it", () => {
  expect(percentOf("fullWidth", SIZES, 1, AREA)).toBe(200);
  expect(percentOf("fullWidth", SIZES, 3, AREA)).toBe(100);
  expect(percentOf("wholePage", SIZES, 1, AREA)).toBe(100);
  expect(percentOf(300, SIZES, 1, AREA)).toBe(300);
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
