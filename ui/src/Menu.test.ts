// Places the context menu so that it stays inside the window, and shows
// the items that do not apply as disabled.
import { render, screen } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import Menu from "./Menu.svelte";

const items = [{ label: "Open", onselect: () => {} }];

/** jsdom has no layout: give the menu 200 x 100 and the window a size. */
function open(x: number, y: number, width = 800, height = 600) {
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockReturnValue(
    new DOMRect(0, 0, 200, 100),
  );
  vi.stubGlobal("innerWidth", width);
  vi.stubGlobal("innerHeight", height);
  render(Menu, { label: "Score", x, y, items, onclose: () => {} });
  const { left, top } = screen.getByRole("menu", { name: "Score" }).style;
  return [left, top];
}

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

test("opens at the point when it fits", () => {
  expect(open(100, 50)).toEqual(["100px", "50px"]);
});

test("opens to the left of the point near the right edge", () => {
  expect(open(700, 50)).toEqual(["500px", "50px"]);
});

test("opens above the point near the bottom edge", () => {
  expect(open(100, 550)).toEqual(["100px", "450px"]);
});

test("stays inside a window too small for it", () => {
  expect(open(100, 60, 150, 80)).toEqual(["0px", "0px"]);
});

test("a disabled item is shown and reachable but cannot be chosen", async () => {
  const onselect = vi.fn();
  const onclose = vi.fn();
  render(Menu, {
    label: "Scores",
    x: 0,
    y: 0,
    items: [
      { label: "Open", disabled: true, onselect },
      { label: "Delete", onselect },
    ],
    onclose,
  });
  const item = screen.getByRole("menuitem", { name: "Open" });
  expect(item).toHaveAttribute("aria-disabled", "true");
  expect(item).toHaveFocus();
  const user = userEvent.setup();
  await user.click(item);
  await user.keyboard("{Enter}");
  expect(onselect).not.toHaveBeenCalled();
  expect(onclose).not.toHaveBeenCalled();
  await user.keyboard("{ArrowDown}");
  expect(screen.getByRole("menuitem", { name: "Delete" })).toHaveAttribute(
    "aria-disabled",
    "false",
  );
});
