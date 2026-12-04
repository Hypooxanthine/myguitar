import { expect, test } from "vitest";
import { anchorAt, scrollToKeep } from "./anchor";

const rect = (left: number, top: number, width: number, height: number) =>
  ({ left, top, width, height }) as DOMRect;

test("an anchor is the share of the page under a point", () => {
  expect(anchorAt(rect(-100, 50, 400, 800), 100, 250)).toEqual({
    x: 100,
    y: 250,
    fx: 0.5,
    fy: 0.25,
  });
});

test("the scroll that brings the anchored share back under its point", () => {
  const anchor = anchorAt(rect(0, -150, 400, 600), 200, 300);
  expect(scrollToKeep(rect(0, -150, 800, 1200), anchor)).toEqual({
    left: 200,
    top: 450,
  });
  expect(scrollToKeep(rect(0, -150, 400, 600), anchor)).toEqual({
    left: 0,
    top: 0,
  });
});

test("a page without size anchors at its corner", () => {
  expect(anchorAt(rect(10, 20, 0, 0), 10, 20)).toEqual({
    x: 10,
    y: 20,
    fx: 0,
    fy: 0,
  });
});
