import { expect, test } from "vitest";
import { end, glide } from "./autoscroll";
import type { Layout, Sheet } from "./layout";

/** A sheet of `length` pixels along the scrolling, from `start`. */
function sheet(first: number, start: number, length: number): Sheet {
  const box = { left: 0, top: start, width: 300, height: length };
  return { first, box, pages: [{ page: first, box }] };
}

/** Three sheets in a column: 0–400, gap, 410–1210 (twice as high),
 * gap, 1220–1620; the content ends 10 pixels below. */
const column: Layout = {
  content: { width: 300, height: 1630 },
  sheets: [sheet(1, 0, 400), sheet(2, 410, 800), sheet(3, 1220, 400)],
};
const area = { width: 300, height: 200 };

test("the Spread at the centre, with its gap after, crosses it in a Spread time", () => {
  // The centre is at 100: the first sheet and its gap are 410 pixels.
  expect(glide(column, "vertical", area, 0, 1, 10)).toBeCloseTo(41);
});

test("a larger Spread scrolls faster, in the same time", () => {
  // The centre at 600 is in the second sheet: 810 pixels with its gap.
  expect(glide(column, "vertical", area, 500, 1, 10)).toBeCloseTo(581);
});

test("a long step changes speed at each Spread it crosses", () => {
  // From a centre at 100, the second sheet at 410 is reached in 310/41 s,
  // then it runs at 81 px/s.
  const reached = 310 / 41;
  expect(glide(column, "vertical", area, 0, reached, 10)).toBeCloseTo(310);
  expect(glide(column, "vertical", area, 0, reached + 2, 10)).toBeCloseTo(
    310 + 2 * 81,
  );
});

test("it stops at the end of the content", () => {
  expect(end(column, "vertical", area)).toBe(1430);
  expect(glide(column, "vertical", area, 1400, 60, 10)).toBe(1430);
  expect(glide(column, "vertical", area, 1430, 1, 10)).toBe(1430);
});

test("before the first Spread, it moves at the first one's speed", () => {
  const padded: Layout = {
    content: { width: 300, height: 2000 },
    sheets: [sheet(1, 500, 400), sheet(2, 910, 400)],
  };
  expect(glide(padded, "vertical", area, 0, 1, 10)).toBeCloseTo(41);
});

test("Horizontal, it moves along the row by the width of each Spread", () => {
  const row: Layout = {
    content: { width: 1000, height: 300 },
    sheets: [
      {
        first: 1,
        box: { left: 0, top: 0, width: 480, height: 300 },
        pages: [],
      },
      {
        first: 3,
        box: { left: 500, top: 0, width: 480, height: 300 },
        pages: [],
      },
    ],
  };
  const wide = { width: 400, height: 300 };
  expect(end(row, "horizontal", wide)).toBe(600);
  expect(glide(row, "horizontal", wide, 0, 1, 5)).toBeCloseTo(100);
});

test("the last Spread, alone, moves by its own length", () => {
  const one: Layout = {
    content: { width: 300, height: 1000 },
    sheets: [sheet(1, 0, 1000)],
  };
  expect(glide(one, "vertical", area, 0, 1, 10)).toBeCloseTo(100);
});

test("without a Spread, it stays within the content", () => {
  const empty: Layout = { content: { width: 300, height: 200 }, sheets: [] };
  expect(glide(empty, "vertical", area, 50, 1, 10)).toBe(0);
});
