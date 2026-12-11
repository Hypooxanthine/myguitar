import { expect, test } from "vitest";
import type { Place } from "./backend";
import { edgeBetween, pathThrough } from "./stroke";

/** Shares compared to a billionth: their sums are not exact. */
const near = ({ x, y }: Place) => ({
  x: expect.closeTo(x, 9),
  y: expect.closeTo(y, 9),
});

test("a line leaving the page stops at its edge", () => {
  expect(edgeBetween({ x: 0.5, y: 0.5 }, { x: 1.5, y: 0.5 })).toEqual(
    near({ x: 1, y: 0.5 }),
  );
  expect(edgeBetween({ x: 0.5, y: 0.5 }, { x: 0.5, y: -0.5 })).toEqual(
    near({ x: 0.5, y: 0 }),
  );
  // Through a corner: the edge it meets first.
  expect(edgeBetween({ x: 0.5, y: 0.8 }, { x: 1.5, y: 1.3 })).toEqual(
    near({ x: 0.9, y: 1 }),
  );
  expect(edgeBetween({ x: 0.2, y: 0.5 }, { x: -0.2, y: 0.9 })).toEqual(
    near({ x: 0, y: 0.7 }),
  );
});

test("a stroke is drawn as a curve through its points", () => {
  expect(pathThrough([])).toBe("");
  // A dot: a line that goes nowhere, which the round cap shows.
  expect(pathThrough([{ x: 1, y: 2 }])).toBe("M 1 2 L 1 2");
  expect(
    pathThrough([
      { x: 0, y: 0 },
      { x: 10.123, y: 0 },
    ]),
  ).toBe("M 0 0 L 10.12 0");
  expect(
    pathThrough([
      { x: 0, y: 0 },
      { x: 10, y: 0 },
      { x: 10, y: 10 },
      { x: 20, y: 10 },
    ]),
  ).toBe("M 0 0 Q 10 0 10 5 Q 10 10 15 10 L 20 10");
});
