// Drives the library: import, filter, and every action on scores and tags.
import { fireEvent, render, screen, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { expect, test, vi } from "vitest";
import type { LibraryAction, LibraryView } from "./backend";
import Library from "./Library.svelte";
import { fakePlatform, importView, libraryView, score } from "./testing";

function setup(view: LibraryView = libraryView()) {
  const act = vi.fn(async (_: LibraryAction) => {});
  const fake = fakePlatform();
  const rendered = render(Library, { view, act, platform: fake.platform });
  return {
    act,
    fake,
    user: userEvent.setup(),
    show: (next: LibraryView) =>
      rendered.rerender({ view: next, act, platform: fake.platform }),
    unmount: rendered.unmount,
  };
}

const button = (name: string | RegExp) => screen.getByRole("button", { name });
const list = () => screen.getByRole("listbox", { name: "Scores" });
const title = (name: string) => within(list()).getByRole("option", { name });
/** The ⋯ button of a score, for the mouse: inside an option, it is not a
 * button for assistive technologies, which use the context menu key. */
const more = (name: string) => within(title(name)).getByText("⋯");

test("lists the scores with their tags, and where they are stored", () => {
  setup();
  expect(title("Layla")).toBeInTheDocument();
  expect(screen.getByText("Clapton · Folk")).toBeInTheDocument();
  expect(screen.getByText("2 of 2 scores")).toBeInTheDocument();
  expect(
    screen.getByText(/Stored in C:\\Users\\me\\Documents/),
  ).toBeInTheDocument();
  expect(button("Clapton 2")).toHaveAttribute("aria-pressed", "false");
});

test("an empty library invites to import", () => {
  setup(libraryView({ total: 0, scores: [], tags: [] }));
  expect(screen.getByText(/Your library is empty/)).toBeInTheDocument();
  expect(screen.queryByRole("group", { name: "Tags" })).toBeNull();
});

test("a read-only library never invites to import", () => {
  // Its index is unreadable: it shows no score, but it is not empty.
  setup(
    libraryView({
      broken: "its index is damaged",
      total: 0,
      scores: [],
      tags: [],
    }),
  );
  expect(screen.getByRole("alert")).toHaveTextContent(/read-only/);
  expect(screen.queryByText(/Your library is empty/)).toBeNull();
  expect(button("Import files")).toBeDisabled();
});

test("says when no score matches the filter", () => {
  setup(libraryView({ scores: [] }));
  expect(screen.getByText("No score matches.")).toBeInTheDocument();
  expect(screen.getByText("0 of 2 scores")).toBeInTheDocument();
});

test("a missing file is shown on its score", () => {
  setup(libraryView({ scores: [score({ missing: true })] }));
  expect(title("Layla Missing file")).toBeInTheDocument();
});

test("typing a character out of a text field searches with it", async () => {
  const { act, user } = setup(libraryView({ search: "la" }));
  const search = screen.getByRole("searchbox", {
    name: "Search titles and tags",
  });
  await user.click(title("Layla"));
  await user.keyboard("y");
  expect(search).toHaveFocus();
  expect(search).toHaveValue("lay");
  expect(act).toHaveBeenLastCalledWith({ type: "setSearch", text: "lay" });
});

test("a dead key moves to the search, which composes its character", () => {
  setup();
  const search = screen.getByRole("searchbox", {
    name: "Search titles and tags",
  });
  const event = new KeyboardEvent("keydown", {
    key: "Dead",
    bubbles: true,
    cancelable: true,
  });
  title("Layla").dispatchEvent(event);
  expect(search).toHaveFocus();
  expect(event.defaultPrevented).toBe(false);
});

test("keys that type no text keep their place", async () => {
  const { user } = setup();
  await user.click(title("Layla"));
  await user.keyboard("{Control>}f{/Control}");
  expect(title("Layla")).toHaveFocus();
  // Space keeps clicking the focused button.
  button("Clapton 2").focus();
  await user.keyboard(" ");
  expect(button("Clapton 2")).toHaveFocus();
});

test("a text field, a dialog or a menu keeps the typed text", async () => {
  const { user } = setup();
  const search = screen.getByRole("searchbox", {
    name: "Search titles and tags",
  });
  await user.pointer({ keys: "[MouseRight]", target: title("Layla") });
  await user.keyboard("r");
  expect(search).not.toHaveFocus();
  await user.keyboard("{Escape}");
  title("Layla").focus();
  await user.keyboard("{F2}");
  const field = screen.getByRole("textbox", { name: "Title" });
  await user.keyboard("x");
  expect(field).toHaveFocus();
  expect(search).toHaveValue("");
});

test("typing searches the titles and the tags", async () => {
  const { act, user } = setup();
  await user.type(
    screen.getByRole("searchbox", { name: "Search titles and tags" }),
    "la",
  );
  expect(act).toHaveBeenLastCalledWith({ type: "setSearch", text: "la" });
});

test("the search is marked in the title and the tags", () => {
  setup(
    libraryView({
      search: "la",
      scores: [
        score({
          markedTitle: [
            { text: "La", marked: true },
            { text: "y", marked: false },
            { text: "la", marked: true },
          ],
          markedTags: [
            [
              { text: "C", marked: false },
              { text: "la", marked: true },
              { text: "pton", marked: false },
            ],
            [{ text: "Blues", marked: false }],
          ],
        }),
      ],
    }),
  );
  const row = title("Layla");
  expect(
    within(row)
      .getAllByRole("mark")
      .map((mark) => mark.textContent),
  ).toEqual(["La", "la", "la"]);
  // Tags where the search is found come first, as the view sends them.
  expect(row).toHaveTextContent(/^Layla Clapton · Blues/);
});

test("tags filter the scores", async () => {
  const { act, user, show } = setup();
  expect(button("Clear")).toBeDisabled();
  await user.click(button("Blues 1"));
  expect(act).toHaveBeenLastCalledWith({ type: "toggleTag", tag: "Blues" });
  show(
    libraryView({
      tags: [{ name: "Blues", count: 1, selected: true }],
    }),
  );
  expect(button("Blues 1")).toHaveAttribute("aria-pressed", "true");
  await user.click(button("Clear"));
  expect(act).toHaveBeenLastCalledWith({ type: "clearTags" });
});

test("a line sets apart the tags that no shown score carries", async () => {
  const separator = () =>
    screen.queryByRole("separator", { hidden: true }) as HTMLElement | null;
  const { act, user, show } = setup(
    libraryView({
      tags: [
        { name: "Folk", count: 0, selected: true },
        { name: "Blues", count: 1, selected: false },
        { name: "Clapton", count: 0, selected: false },
        { name: "Jazz", count: 0, selected: false },
      ],
    }),
  );
  // Decorative: each tag already tells its count.
  expect(separator()).toHaveAttribute("aria-hidden", "true");
  expect(separator()?.previousElementSibling).toBe(button("Blues 1"));
  expect(separator()?.nextElementSibling).toBe(button("Clapton 0"));
  // Below it, tags look faded but still work.
  expect(button("Clapton 0")).toHaveClass("uncounted");
  expect(button("Blues 1")).not.toHaveClass("uncounted");
  expect(button("Folk 0")).not.toHaveClass("uncounted");
  await user.click(button("Clapton 0"));
  expect(act).toHaveBeenLastCalledWith({ type: "toggleTag", tag: "Clapton" });
  // Nothing to set apart: every tag counts a score, or none does.
  show(libraryView({ tags: [{ name: "Blues", count: 1, selected: false }] }));
  expect(separator()).toBeNull();
  show(libraryView({ tags: [{ name: "Blues", count: 0, selected: false }] }));
  expect(separator()).toBeNull();
});

test("picked files and folders are prepared for import", async () => {
  const { act, fake, user } = setup();
  await user.click(button("Import files"));
  expect(act).not.toHaveBeenCalled();
  fake.files = ["C:\\In\\a.pdf"];
  await user.click(button("Import files"));
  expect(act).toHaveBeenLastCalledWith({
    type: "prepareImport",
    paths: ["C:\\In\\a.pdf"],
  });
  fake.folders = ["C:\\In"];
  await user.click(button("Import folders"));
  expect(act).toHaveBeenLastCalledWith({
    type: "prepareImport",
    paths: ["C:\\In"],
  });
});

/** Places the score column at x 300–800, y 0–600, as a browser would. */
function placeScoreColumn() {
  const column = screen.getByRole("region", { name: "Score list" });
  vi.spyOn(column, "getBoundingClientRect").mockReturnValue(
    new DOMRect(300, 0, 500, 600),
  );
}

test("files dropped on the score column are prepared for import", async () => {
  const { act, fake, unmount } = setup();
  placeScoreColumn();
  await vi.waitFor(() => expect(fake.platform.onDrag).toHaveBeenCalled());
  fake.drag({ type: "over", x: 400, y: 100 });
  expect(await screen.findByText("Drop to import")).toBeInTheDocument();
  fake.drag({ type: "leave" });
  await vi.waitFor(() =>
    expect(screen.queryByText("Drop to import")).toBeNull(),
  );
  fake.drag({ type: "drop", x: 400, y: 100, paths: [] });
  expect(act).not.toHaveBeenCalled();
  const paths = ["C:\\In", "C:\\x.pdf"];
  fake.drag({ type: "drop", x: 400, y: 100, paths });
  expect(act).toHaveBeenCalledWith({
    type: "prepareImport",
    paths,
  });
  unmount();
  expect(fake.stopped).toBe(true);
});

test("files dragged outside the score column are not imported", async () => {
  const { act, fake } = setup();
  placeScoreColumn();
  await vi.waitFor(() => expect(fake.platform.onDrag).toHaveBeenCalled());
  fake.drag({ type: "over", x: 400, y: 100 });
  expect(await screen.findByText("Drop to import")).toBeInTheDocument();
  fake.drag({ type: "over", x: 100, y: 100 });
  await vi.waitFor(() =>
    expect(screen.queryByText("Drop to import")).toBeNull(),
  );
  const paths = ["C:\\x.pdf"];
  fake.drag({ type: "drop", x: 100, y: 100, paths });
  fake.drag({ type: "drop", x: 900, y: 100, paths });
  fake.drag({ type: "drop", x: 400, y: 700, paths });
  expect(act).not.toHaveBeenCalled();
});

test("the filter sits apart from the score list", () => {
  setup();
  const filter = screen.getByRole("complementary", { name: "Filter" });
  within(filter).getByRole("searchbox", { name: "Search titles and tags" });
  within(filter).getByRole("group", { name: "Tags" });
  within(filter).getByRole("button", { name: "Clear" });
  const column = screen.getByRole("region", { name: "Score list" });
  within(column).getByRole("button", { name: "Import files" });
  within(column).getByRole("listbox", { name: "Scores" });
  within(column).getByText("2 of 2 scores");
});

test("a score shows its full title on hover", () => {
  setup();
  expect(within(title("Layla")).getByText("Layla")).toHaveAttribute(
    "title",
    "Layla",
  );
});

test("stops listening to drags even if unmounted before listening", async () => {
  const fake = fakePlatform();
  const { unmount } = render(Library, {
    view: libraryView(),
    act: vi.fn(async () => {}),
    platform: fake.platform,
  });
  unmount();
  await vi.waitFor(() => expect(fake.stopped).toBe(true));
});

test("a read-only library explains why and refuses changes", async () => {
  const { act, fake, user } = setup(
    libraryView({ broken: "its index is damaged" }),
  );
  expect(screen.getByRole("alert")).toHaveTextContent(
    "The library is read-only: its index is damaged",
  );
  expect(button("Import files")).toBeDisabled();
  expect(more("Layla")).toBeDisabled();
  await fireEvent.contextMenu(title("Layla"));
  await fireEvent.contextMenu(button("Blues 1"));
  expect(screen.queryByRole("menu")).toBeNull();
  title("Layla").focus();
  await user.keyboard("{F2}{Delete}");
  expect(screen.queryByRole("dialog")).toBeNull();
  placeScoreColumn();
  await vi.waitFor(() => expect(fake.platform.onDrag).toHaveBeenCalled());
  fake.drag({ type: "over", x: 400, y: 100 });
  fake.drag({ type: "drop", x: 400, y: 100, paths: ["C:\\x.pdf"] });
  expect(screen.queryByText("Drop to import")).toBeNull();
  expect(act).not.toHaveBeenCalled();
});

test("the outcome of an import is shown until dismissed", async () => {
  const { act, user } = setup(libraryView({ notice: "3 scores imported" }));
  expect(screen.getByText(/3 scores imported/)).toHaveRole("status");
  await user.click(button("Dismiss"));
  expect(act).toHaveBeenCalledWith({ type: "dismissNotice" });
});

test("the order sorts the list by title or by last opened", async () => {
  const { act, user, show } = setup();
  const order = screen.getByRole("combobox", { name: "Order" });
  expect(order).toHaveValue("title");
  await user.selectOptions(order, "Last opened");
  expect(act).toHaveBeenLastCalledWith({
    type: "setOrder",
    order: "lastOpened",
  });
  show(libraryView({ order: "lastOpened" }));
  expect(order).toHaveValue("lastOpened");
});

test("the tag order sorts the tags by name or by scores", async () => {
  const { act, user, show } = setup();
  const order = screen.getByRole("combobox", { name: "Tag order" });
  expect(order).toHaveValue("name");
  await user.selectOptions(order, "Scores");
  expect(act).toHaveBeenLastCalledWith({
    type: "setTagOrder",
    order: "scores",
  });
  show(libraryView({ tagOrder: "scores" }));
  expect(order).toHaveValue("scores");
});

test("an opened score keeps the focus when it moves to the top", async () => {
  const { act, user, show } = setup(libraryView({ order: "lastOpened" }));
  const layla = score();
  const tears = score({ id: 2, title: "Tears in Heaven" });
  act.mockImplementation(async () => {
    show(libraryView({ order: "lastOpened", scores: [tears, layla] }));
    // A browser may blur a focused element moved in the page; jsdom does not.
    (document.activeElement as HTMLElement).blur();
  });
  title("Tears in Heaven").focus();
  await user.keyboard("{Enter}");
  expect(act).toHaveBeenCalledWith({ type: "openScore", id: 2 });
  expect(within(list()).getAllByRole("option")[0]).toBe(
    title("Tears in Heaven"),
  );
  expect(title("Tears in Heaven")).toHaveFocus();
});

test("a score opens in the viewer on double-click or Enter, not on a single click", async () => {
  const { act, user } = setup();
  await user.click(title("Layla"));
  expect(act).not.toHaveBeenCalledWith({ type: "openScore", id: 1 });
  await user.dblClick(title("Layla"));
  expect(act).toHaveBeenCalledWith({ type: "openScore", id: 1 });
  act.mockClear();
  title("Tears in Heaven").focus();
  await user.keyboard("{Enter}");
  expect(act).toHaveBeenCalledWith({ type: "openScore", id: 2 });
});

test("F2 renames a score", async () => {
  const { act, user } = setup();
  title("Layla").focus();
  await user.keyboard("{F2}");
  const dialog = screen.getByRole("dialog", { name: "Rename score" });
  const field = within(dialog).getByRole("textbox", { name: "Title" });
  expect(field).toHaveValue("Layla");
  expect(field).toHaveFocus();
  await user.clear(field);
  expect(within(dialog).getByRole("button", { name: "Rename" })).toBeDisabled();
  await user.type(field, "Layla (live){Enter}");
  expect(act).toHaveBeenCalledWith({
    type: "renameScore",
    id: 1,
    title: "Layla (live)",
  });
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("typing in the rename dialog replaces the title, as in the explorer", async () => {
  const { act, user } = setup();
  title("Layla").focus();
  await user.keyboard("{F2}Bell Bottom Blues{Enter}");
  expect(act).toHaveBeenCalledWith({
    type: "renameScore",
    id: 1,
    title: "Bell Bottom Blues",
  });
});

test("the keyboard stays on a renamed score that moves in the list", async () => {
  const layla = score();
  const tears = score({ id: 2, title: "Tears in Heaven", tags: [] });
  const wonderful = score({ id: 3, title: "Wonderful Tonight", tags: [] });
  const { act, user, show } = setup(
    libraryView({ total: 3, scores: [layla, tears, wonderful] }),
  );
  // Renamed “A Wonderful Tonight”, it moves from last to first.
  const renamed = score({ id: 3, title: "A Wonderful Tonight", tags: [] });
  act.mockImplementation(async () =>
    show(libraryView({ total: 3, scores: [renamed, layla, tears] })),
  );
  title("Wonderful Tonight").focus();
  await user.keyboard("{F2}A Wonderful Tonight{Enter}");
  await vi.waitFor(() => expect(title("A Wonderful Tonight")).toHaveFocus());
});

test("after a delete, the keyboard is back on the list", async () => {
  const { act, user, show } = setup(
    libraryView({
      scores: [
        score({ selected: true }),
        score({ id: 2, title: "Tears in Heaven" }),
      ],
    }),
  );
  act.mockImplementation(async () =>
    show(
      libraryView({
        total: 1,
        scores: [score({ id: 2, title: "Tears in Heaven" })],
      }),
    ),
  );
  title("Layla").focus();
  await user.keyboard("{Delete}");
  await user.click(button("Delete"));
  await vi.waitFor(() => expect(title("Tears in Heaven")).toHaveFocus());
});

test("Escape or Cancel closes a dialog without acting", async () => {
  const { act, user } = setup();
  title("Layla").focus();
  await user.keyboard("{F2}");
  await user.keyboard("{Escape}");
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(title("Layla")).toHaveFocus();
  await user.keyboard("{F2}");
  await user.click(button("Cancel"));
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(act).not.toHaveBeenCalled();
});

test("the focus stays inside a dialog", async () => {
  const { user } = setup();
  title("Layla").focus();
  await user.keyboard("{F2}");
  const dialog = screen.getByRole("dialog");
  const field = within(dialog).getByRole("textbox");
  await user.tab();
  await user.tab();
  expect(within(dialog).getByRole("button", { name: "Rename" })).toHaveFocus();
  await user.tab();
  expect(field).toHaveFocus();
  await user.tab({ shift: true });
  expect(within(dialog).getByRole("button", { name: "Rename" })).toHaveFocus();
});

test("Delete removes the selected scores after confirmation", async () => {
  const { act, user, show } = setup();
  title("Layla").focus();
  await user.keyboard("{Delete}");
  expect(screen.queryByRole("dialog")).toBeNull();
  show(libraryView({ scores: [score({ selected: true }), score({ id: 2 })] }));
  await user.keyboard("{Delete}");
  const dialog = screen.getByRole("dialog", { name: "Delete score" });
  expect(dialog).toHaveTextContent(
    "Delete “Layla” from the library? The original file is kept.",
  );
  await user.click(within(dialog).getByRole("button", { name: "Delete" }));
  expect(act).toHaveBeenCalledWith({ type: "deleteSelected" });
  show(
    libraryView({
      scores: [
        score({ selected: true }),
        score({ id: 2, title: "Tears", selected: true }),
      ],
    }),
  );
  title("Layla").focus();
  await user.keyboard("{Delete}");
  expect(
    screen.getByRole("dialog", { name: "Delete scores" }),
  ).toHaveTextContent(
    "Delete 2 scores from the library? The original files are kept.",
  );
});

test("a click selects a score; Ctrl and Shift change the selection", async () => {
  const { act, user } = setup();
  await user.click(title("Tears in Heaven"));
  expect(act).toHaveBeenLastCalledWith({
    type: "select",
    id: 2,
    mode: "replace",
  });
  const clicks: [string, string][] = [
    ["{Control>}", "toggle"],
    ["{Shift>}", "range"],
    ["{Control>}{Shift>}", "addRange"],
  ];
  for (const [keys, mode] of clicks) {
    await user.keyboard(keys);
    await user.click(title("Layla"));
    await user.keyboard("{/Shift}{/Control}");
    expect(act).toHaveBeenLastCalledWith({ type: "select", id: 1, mode });
  }
});

test("the selection is shown on the scores and counted", async () => {
  const { show } = setup();
  expect(list()).toHaveAttribute("aria-multiselectable", "true");
  expect(title("Layla")).toHaveAttribute("aria-selected", "false");
  expect(screen.queryByText(/selected/)).toBeNull();
  show(
    libraryView({
      scores: [score({ selected: true }), score({ id: 2, title: "Tears" })],
    }),
  );
  expect(title("Layla")).toHaveAttribute("aria-selected", "true");
  expect(screen.getByText("1 score selected")).toHaveRole("status");
  show(
    libraryView({
      scores: [
        score({ selected: true }),
        score({ id: 2, title: "Tears", selected: true }),
      ],
    }),
  );
  expect(screen.getByText("2 scores selected")).toBeInTheDocument();
});

test("a click on the empty list clears the selection", async () => {
  const { act, user } = setup();
  await user.click(list());
  expect(act).toHaveBeenLastCalledWith({ type: "clearSelection" });
});

test("the arrow keys move the selection, with Shift extend it, with Ctrl only move", async () => {
  const { act, user } = setup(
    libraryView({
      scores: [
        score({ id: 1, title: "A" }),
        score({ id: 2, title: "B" }),
        score({ id: 3, title: "C" }),
      ],
    }),
  );
  // One stop in the tab order: the list is entered once.
  expect(title("A")).toHaveAttribute("tabindex", "0");
  expect(title("B")).toHaveAttribute("tabindex", "-1");
  title("A").focus();
  await user.keyboard("{ArrowDown}");
  expect(title("B")).toHaveFocus();
  expect(act).toHaveBeenLastCalledWith({
    type: "select",
    id: 2,
    mode: "replace",
  });
  await user.keyboard("{Shift>}{ArrowDown}{/Shift}");
  expect(act).toHaveBeenLastCalledWith({
    type: "select",
    id: 3,
    mode: "range",
  });
  await user.keyboard("{ArrowDown}");
  expect(title("C")).toHaveFocus();
  act.mockClear();
  await user.keyboard("{Control>}{ArrowUp}{/Control}");
  expect(title("B")).toHaveFocus();
  expect(act).not.toHaveBeenCalled();
  await user.keyboard("{Control>} {/Control}");
  expect(act).toHaveBeenLastCalledWith({
    type: "select",
    id: 2,
    mode: "toggle",
  });
  await user.keyboard("{Home}");
  expect(title("A")).toHaveFocus();
  await user.keyboard("{End}");
  expect(title("C")).toHaveFocus();
  expect(act).toHaveBeenLastCalledWith({
    type: "select",
    id: 3,
    mode: "replace",
  });
});

test("Ctrl+A selects every score shown and Escape clears the selection", async () => {
  const { act, user, show } = setup();
  await user.type(screen.getByRole("searchbox"), "{Control>}a{/Control}");
  expect(act).not.toHaveBeenCalledWith({ type: "selectAll" });
  title("Layla").focus();
  await user.keyboard("{Escape}");
  expect(act).not.toHaveBeenCalledWith({ type: "clearSelection" });
  await user.keyboard("{Control>}a{/Control}");
  expect(act).toHaveBeenLastCalledWith({ type: "selectAll" });
  show(libraryView({ scores: [score({ selected: true })] }));
  await user.keyboard("{Escape}");
  expect(act).toHaveBeenLastCalledWith({ type: "clearSelection" });
});

test("with several scores selected, Enter and F2 do nothing", async () => {
  const { act, user } = setup(
    libraryView({
      scores: [
        score({ selected: true }),
        score({ id: 2, title: "Tears in Heaven", selected: true }),
      ],
    }),
  );
  title("Layla").focus();
  await user.keyboard("{Enter}{F2}");
  expect(act).not.toHaveBeenCalled();
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("a right-click selects an unselected score alone, keeps a selected one", async () => {
  const { act, user, show } = setup();
  await fireEvent.contextMenu(title("Layla"));
  expect(act).toHaveBeenLastCalledWith({
    type: "select",
    id: 1,
    mode: "replace",
  });
  await user.keyboard("{Escape}");
  act.mockClear();
  show(libraryView({ scores: [score({ selected: true })] }));
  await fireEvent.contextMenu(title("Layla"));
  await user.click(more("Layla"));
  expect(act).not.toHaveBeenCalled();
});

test("on several selected scores, the menu disables what acts on one", async () => {
  setup(
    libraryView({
      scores: [
        score({ selected: true }),
        score({ id: 2, title: "Tears in Heaven", selected: true }),
      ],
    }),
  );
  await fireEvent.contextMenu(title("Layla"));
  const menu = screen.getByRole("menu", { name: "2 scores" });
  for (const name of [
    "^Open Enter$",
    "Open in default app",
    "Rename",
    "Edit tags",
    "Show source",
  ]) {
    expect(
      within(menu).getByRole("menuitem", { name: new RegExp(name) }),
    ).toHaveAttribute("aria-disabled", "true");
  }
  const remove = within(menu).getByRole("menuitem", {
    name: "Delete 2 scores Del",
  });
  expect(remove).toHaveAttribute("aria-disabled", "false");
  await userEvent.click(remove);
  expect(screen.getByRole("dialog", { name: "Delete scores" })).toBeVisible();
});

test("all tags are removed from the selected scores after confirmation", async () => {
  const { act, user, show } = setup();
  await user.click(more("Layla"));
  await user.click(screen.getByRole("menuitem", { name: "Remove all tags" }));
  const dialog = screen.getByRole("dialog", { name: "Remove all tags" });
  expect(dialog).toHaveTextContent(
    "Remove all tags from “Layla”? The score is kept.",
  );
  await user.click(within(dialog).getByRole("button", { name: "Remove" }));
  expect(act).toHaveBeenLastCalledWith({ type: "removeAllTagsSelected" });
  show(
    libraryView({
      scores: [
        score({ selected: true, tags: [] }),
        score({ id: 2, title: "Tears", selected: true }),
      ],
    }),
  );
  await user.click(more("Layla"));
  await user.click(
    screen.getByRole("menuitem", { name: "Remove all tags from 2 scores" }),
  );
  expect(
    screen.getByRole("dialog", { name: "Remove all tags" }),
  ).toHaveTextContent("Remove all tags from 2 scores? The scores are kept.");
});

test("removing all tags is disabled when no target has any", async () => {
  setup(libraryView({ scores: [score({ tags: [] })] }));
  await fireEvent.contextMenu(title("Layla"));
  expect(
    screen.getByRole("menuitem", { name: "Remove all tags" }),
  ).toHaveAttribute("aria-disabled", "true");
});

test("adding tags acts on several selected scores only", async () => {
  const { act, user } = setup(
    libraryView({
      scores: [
        score({ selected: true }),
        score({ id: 2, title: "Tears in Heaven", selected: true }),
      ],
    }),
  );
  await fireEvent.contextMenu(title("Layla"));
  await user.click(
    screen.getByRole("menuitem", { name: "Add tags to 2 scores" }),
  );
  const dialog = screen.getByRole("dialog", { name: "Add tags to 2 scores" });
  const field = within(dialog).getByRole("combobox", { name: "Tags" });
  expect(field).toHaveFocus();
  const options = [...dialog.querySelectorAll("option")].map((o) => o.value);
  expect(options).toEqual(["Blues", "Clapton", "Folk"]);
  const add = within(dialog).getByRole("button", { name: "Add" });
  expect(add).toBeDisabled();
  await user.type(field, "Jazz{Enter}");
  expect(add).toBeEnabled();
  await user.click(within(dialog).getByRole("button", { name: "Remove Jazz" }));
  expect(add).toBeDisabled();
  await user.type(field, "Live,Jazz");
  expect(add).toBeEnabled();
  await user.click(add);
  expect(act).toHaveBeenLastCalledWith({
    type: "addTagsSelected",
    tags: ["Live", "Jazz"],
  });
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("adding tags is disabled for one score", async () => {
  setup();
  await fireEvent.contextMenu(title("Layla"));
  expect(screen.getByRole("menuitem", { name: "Add tags" })).toHaveAttribute(
    "aria-disabled",
    "true",
  );
});

test("several selected scores are reimported together", async () => {
  const { act } = setup(
    libraryView({
      scores: [
        score({ selected: true }),
        score({ id: 2, title: "Tears in Heaven", selected: true }),
      ],
    }),
  );
  const user = userEvent.setup();
  await user.click(more("Layla"));
  await user.click(screen.getByRole("menuitem", { name: "Reimport 2 scores" }));
  const dialog = screen.getByRole("dialog", { name: "Reimport scores" });
  expect(dialog).toHaveTextContent(
    "Replace the PDFs of 2 scores with the current content of their sources? Their titles and tags are kept.",
  );
  await user.click(within(dialog).getByRole("button", { name: "Reimport" }));
  expect(act).toHaveBeenLastCalledWith({ type: "reimportSelected" });
});

async function chooseFromMenu(
  user: ReturnType<typeof userEvent.setup>,
  entry: string,
) {
  await user.click(more("Layla"));
  await user.click(screen.getByRole("menuitem", { name: new RegExp(entry) }));
}

test("the menu of a score offers every action", async () => {
  const { act, user } = setup();
  await chooseFromMenu(user, "^Open Enter$");
  expect(act).toHaveBeenLastCalledWith({ type: "openScore", id: 1 });
  await chooseFromMenu(user, "Open in default app");
  expect(act).toHaveBeenLastCalledWith({ type: "openInDefaultApp", id: 1 });
  await chooseFromMenu(user, "Show source in Explorer");
  expect(act).toHaveBeenLastCalledWith({ type: "revealSource", id: 1 });
  await chooseFromMenu(user, "Reimport");
  await user.click(
    within(screen.getByRole("dialog", { name: "Reimport score" })).getByRole(
      "button",
      { name: "Reimport" },
    ),
  );
  expect(act).toHaveBeenLastCalledWith({ type: "reimportSelected" });
  await chooseFromMenu(user, "Delete");
  expect(screen.getByRole("dialog", { name: "Delete score" })).toBeVisible();
  await user.click(button("Cancel"));
  await chooseFromMenu(user, "Rename");
  expect(screen.getByRole("dialog", { name: "Rename score" })).toBeVisible();
});

test("a right-click opens the menu of a score at the pointer", async () => {
  setup();
  await fireEvent.contextMenu(title("Layla"), { clientX: 40, clientY: 60 });
  const menu = screen.getByRole("menu", { name: "Layla" });
  expect(menu).toHaveStyle({ left: "40px", top: "60px" });
  expect(screen.getByRole("menuitem", { name: "Open Enter" })).toHaveFocus();
});

test("the menu moves with the arrow keys and closes with Escape", async () => {
  const { user } = setup();
  await user.click(more("Layla"));
  const item = (name: RegExp) => screen.getByRole("menuitem", { name });
  await user.keyboard("{ArrowUp}");
  expect(item(/Delete/)).toHaveFocus();
  await user.keyboard("{ArrowDown}");
  expect(item(/^Open Enter$/)).toHaveFocus();
  await user.keyboard("{End}");
  expect(item(/Delete/)).toHaveFocus();
  await user.keyboard("{Home}{ArrowDown}");
  expect(item(/Open in default app/)).toHaveFocus();
  await user.keyboard("x");
  expect(screen.getByRole("menu")).toBeInTheDocument();
  await user.keyboard("{Escape}");
  expect(screen.queryByRole("menu")).toBeNull();
});

test("a click elsewhere closes the menu", async () => {
  const { user } = setup();
  await user.click(more("Layla"));
  await user.click(
    screen.getByRole("menuitem", { name: /Rename/ }).parentElement!,
  );
  expect(screen.getByRole("menu")).toBeInTheDocument();
  await user.click(screen.getByText("2 of 2 scores"));
  expect(screen.queryByRole("menu")).toBeNull();
});

test("the tags of a score are edited with completion", async () => {
  const { act, user } = setup();
  await chooseFromMenu(user, "Edit tags");
  const dialog = screen.getByRole("dialog", { name: "Tags of “Layla”" });
  const field = within(dialog).getByRole("combobox", { name: "Tags" });
  expect(field).toHaveFocus();
  const options = [...dialog.querySelectorAll("option")].map((o) => o.value);
  expect(options).toEqual(["Folk"]);
  await user.click(
    within(dialog).getByRole("button", { name: "Remove Blues" }),
  );
  await user.type(field, "Rock{Enter}clapton,");
  await user.type(field, "  ");
  await user.type(field, "Live");
  await user.click(within(dialog).getByRole("button", { name: "Save" }));
  expect(act).toHaveBeenCalledWith({
    type: "setScoreTags",
    id: 1,
    tags: ["Clapton", "Rock", "Live"],
  });
});

test("a tag can be renamed or deleted from its menu", async () => {
  const { act, user } = setup();
  await fireEvent.contextMenu(button("Blues 1"));
  await user.click(screen.getByRole("menuitem", { name: "Rename" }));
  const dialog = screen.getByRole("dialog", { name: "Rename tag" });
  const field = within(dialog).getByRole("textbox", { name: "Name" });
  await user.clear(field);
  await user.type(field, "Delta blues");
  await user.click(within(dialog).getByRole("button", { name: "Rename" }));
  expect(act).toHaveBeenLastCalledWith({
    type: "renameTag",
    from: "Blues",
    to: "Delta blues",
  });
  await fireEvent.contextMenu(button("Folk 1"));
  await user.click(screen.getByRole("menuitem", { name: "Delete" }));
  const confirm = screen.getByRole("dialog", { name: "Delete tag" });
  expect(confirm).toHaveTextContent("No score is deleted.");
  await user.click(within(confirm).getByRole("button", { name: "Delete" }));
  expect(act).toHaveBeenLastCalledWith({ type: "deleteTag", tag: "Folk" });
});

test("merging two tags needs a confirmation", async () => {
  const { act, user } = setup(
    libraryView({ merge: { from: "blues", into: "Blues" } }),
  );
  const dialog = screen.getByRole("dialog", { name: "Merge tags" });
  expect(dialog).toHaveTextContent("Merge “blues” into “Blues”?");
  await user.click(within(dialog).getByRole("button", { name: "Merge" }));
  expect(act).toHaveBeenLastCalledWith({ type: "confirmMerge" });
  await user.click(within(dialog).getByRole("button", { name: "Cancel" }));
  expect(act).toHaveBeenLastCalledWith({ type: "cancelMerge" });
  await user.keyboard("{Escape}");
  expect(act).toHaveBeenCalledTimes(3);
});

test("the import dialog lists each file and imports the selected ones", async () => {
  const { act, user } = setup(libraryView({ import: importView() }));
  const dialog = screen.getByRole("dialog", { name: "Import 2 files" });
  const files = within(dialog).getByRole("list", { name: "Files" });
  expect(within(files).getByText("Clapton")).toBeInTheDocument();
  expect(within(files).getByText("Duplicate of “Layla”")).toBeInTheDocument();
  const duplicate = within(dialog).getByRole("checkbox", { name: "Layla" });
  expect(duplicate).toBeDisabled();
  await user.click(
    within(dialog).getByRole("checkbox", { name: "Wonderful Tonight" }),
  );
  expect(act).toHaveBeenLastCalledWith({ type: "toggleImportItem", index: 0 });
  await user.type(
    within(dialog).getByRole("combobox", { name: "Add tags to all" }),
    "Live{Enter}",
  );
  expect(act).toHaveBeenLastCalledWith({
    type: "setImportTags",
    tags: ["Live"],
  });
  await user.click(within(dialog).getByRole("button", { name: "Import 1" }));
  expect(act).toHaveBeenLastCalledWith({ type: "confirmImport" });
  await user.click(within(dialog).getByRole("button", { name: "Cancel" }));
  expect(act).toHaveBeenLastCalledWith({ type: "cancelImport" });
});

test("close tags can be kept or replaced during an import", async () => {
  const { act, user } = setup(
    libraryView({
      import: importView({
        proposals: [
          { tag: "Folks", candidates: ["Folk", "Folky"], choice: "Folk" },
        ],
        extra: ["Live"],
      }),
    }),
  );
  const group = screen.getByRole("group", { name: "Folks" });
  expect(
    within(group).getByRole("radio", { name: "Use “Folk”" }),
  ).toBeChecked();
  await user.click(within(group).getByRole("radio", { name: "Use “Folky”" }));
  expect(act).toHaveBeenLastCalledWith({
    type: "chooseTag",
    tag: "Folks",
    choice: "Folky",
  });
  await user.click(within(group).getByRole("radio", { name: "Keep “Folks”" }));
  expect(act).toHaveBeenLastCalledWith({
    type: "chooseTag",
    tag: "Folks",
    choice: null,
  });
  await user.click(button("Remove Live"));
  expect(act).toHaveBeenLastCalledWith({ type: "setImportTags", tags: [] });
});

test("tag suggestions are accepted per file or for all their files", async () => {
  const [first, second] = importView().items;
  const { act, user } = setup(
    libraryView({
      import: importView({
        items: [
          {
            ...first,
            suggestions: [
              { tag: "Corin Ashby", category: "arranger", accepted: false },
              { tag: "Drop D", category: "tuning", accepted: true },
              { tag: "Live", category: null, accepted: false },
            ],
          },
          { ...second, title: "Tears", selectable: true, note: null },
          {
            ...first,
            title: "Layla",
            source: "C:\In\Layla 2.pdf",
            suggestions: [
              { tag: "Drop D", category: "tuning", accepted: false },
            ],
          },
        ],
        suggested: [
          { tag: "Corin Ashby", category: "arranger", items: 1, accepted: 0 },
          { tag: "Drop D", category: "tuning", items: 2, accepted: 1 },
          { tag: "Live", category: null, items: 1, accepted: 1 },
        ],
        hasSuggestions: true,
      }),
    }),
  );
  const dialog = screen.getByRole("dialog", { name: "Import 3 files" });
  const own = within(dialog).getByRole("group", {
    name: "Tag suggestions for Wonderful Tonight",
  });
  expect(
    within(own)
      .getAllByRole("checkbox")
      .map((box) =>
        box.closest("label")?.textContent?.replace(/\s+/g, " ").trim(),
      ),
  ).toEqual(["Corin Ashby (arranger)", "Drop D (tuning)", "Live"]);
  expect(
    within(own).getByRole("checkbox", { name: "Drop D (tuning)" }),
  ).toBeChecked();
  expect(
    within(dialog).queryByRole("group", { name: "Tag suggestions for Tears" }),
  ).toBeNull();
  await user.click(
    within(own).getByRole("checkbox", { name: "Corin Ashby (arranger)" }),
  );
  expect(act).toHaveBeenLastCalledWith({
    type: "acceptSuggestion",
    index: 0,
    tag: "Corin Ashby",
    accepted: true,
  });
  await user.click(
    within(own).getByRole("checkbox", { name: "Drop D (tuning)" }),
  );
  expect(act).toHaveBeenLastCalledWith({
    type: "acceptSuggestion",
    index: 0,
    tag: "Drop D",
    accepted: false,
  });
  const all = within(dialog).getByRole("list", { name: "Tag suggestions" });
  expect(
    within(all)
      .getAllByRole("listitem")
      .map((i) => i.textContent),
  ).toEqual([
    expect.stringMatching(/Corin Ashby.*arranger.*1 file/),
    expect.stringMatching(/Drop D.*tuning.*2 files/),
    expect.stringMatching(/Live.*1 file.*Accepted/),
  ]);
  await user.click(
    within(all).getByRole("button", {
      name: "Accept “Drop D” for its 2 files",
    }),
  );
  expect(act).toHaveBeenLastCalledWith({
    type: "acceptSuggestionForAll",
    tag: "Drop D",
  });
  const accepted = within(all).getByRole("button", {
    name: "“Live” accepted for its 1 file",
  });
  expect(accepted).toHaveAttribute("aria-disabled", "true");
  act.mockClear();
  await user.click(accepted);
  expect(act).not.toHaveBeenCalled();
});

test("the titles printed in the files can be used per file or for all", async () => {
  const [first, second] = importView().items;
  const { act, user } = setup(
    libraryView({
      import: importView({
        items: [
          {
            ...first,
            title: "Lanterns of Avel",
            suggestedTitle: "Lanterns of Avel",
            titleUsed: true,
          },
          second,
          {
            ...first,
            title: "harbour",
            source: "C:\In\harbour.pdf",
            suggestedTitle: "Quiet Harbour",
          },
        ],
        suggestedTitles: 2,
        titlesUsed: 1,
      }),
    }),
  );
  const dialog = screen.getByRole("dialog", { name: "Import 3 files" });
  expect(
    within(dialog).getByRole("checkbox", { name: "Lanterns of Avel" }),
  ).toBeChecked();
  const used = within(dialog).getByRole("checkbox", {
    name: "Printed title “Lanterns of Avel”",
  });
  expect(used).toBeChecked();
  await user.click(used);
  expect(act).toHaveBeenLastCalledWith({
    type: "useImportTitle",
    index: 0,
    used: false,
  });
  await user.click(
    within(dialog).getByRole("checkbox", {
      name: "Printed title “Quiet Harbour”",
    }),
  );
  expect(act).toHaveBeenLastCalledWith({
    type: "useImportTitle",
    index: 2,
    used: true,
  });
  expect(dialog).toHaveTextContent("2 files print another title.");
  await user.click(
    within(dialog).getByRole("button", { name: "Use the printed titles" }),
  );
  expect(act).toHaveBeenLastCalledWith({ type: "useImportTitles" });
});

test("once all printed titles are used, the button says so", async () => {
  const { act, user } = setup(
    libraryView({
      import: importView({ suggestedTitles: 1, titlesUsed: 1 }),
    }),
  );
  const dialog = screen.getByRole("dialog", { name: "Import 2 files" });
  expect(dialog).toHaveTextContent("1 file prints another title.");
  const button = within(dialog).getByRole("button", {
    name: "Printed titles used",
  });
  expect(button).toHaveAttribute("aria-disabled", "true");
  act.mockClear();
  await user.click(button);
  expect(act).not.toHaveBeenCalled();
});

test("no printed title, no button to use them", () => {
  setup(libraryView({ import: importView() }));
  expect(screen.queryByRole("button", { name: /printed titles/i })).toBeNull();
});

test("the relevance level of tag suggestions can be changed", async () => {
  const { act, user } = setup(
    libraryView({
      import: importView({
        relevance: "few",
        hasSuggestions: true,
        suggested: [],
      }),
    }),
  );
  const dialog = screen.getByRole("dialog", { name: "Import 2 files" });
  const level = within(dialog).getByRole("radiogroup", { name: "Relevance" });
  expect(
    within(level)
      .getAllByRole("radio")
      .map((radio) => radio.closest("label")?.textContent?.trim()),
  ).toEqual(["Few", "Balanced", "Many"]);
  expect(within(level).getByRole("radio", { name: "Few" })).toBeChecked();
  expect(dialog).toHaveTextContent("No tag suggestion at this level.");
  await user.click(within(level).getByRole("radio", { name: "Many" }));
  expect(act).toHaveBeenLastCalledWith({
    type: "setRelevance",
    relevance: "many",
  });
});

test("without tag suggestions, no relevance level", () => {
  setup(libraryView({ import: importView() }));
  expect(screen.queryByRole("radiogroup", { name: "Relevance" })).toBeNull();
  expect(screen.queryByText("Tag suggestions")).toBeNull();
});

test("an import with nothing to import says so", async () => {
  const { act, user } = setup(
    libraryView({
      import: importView({ items: [], selected: 0, unreadable: 1 }),
    }),
  );
  const dialog = screen.getByRole("dialog", { name: "Import 0 files" });
  expect(dialog).toHaveTextContent("No PDF file found.");
  expect(dialog).toHaveTextContent("1 item could not be read.");
  expect(
    within(dialog).getByRole("button", { name: "Import 0" }),
  ).toBeDisabled();
  await user.keyboard("{Escape}");
  expect(act).toHaveBeenLastCalledWith({ type: "cancelImport" });
});

test("a single file import is named in the singular", () => {
  setup(
    libraryView({
      import: importView({
        items: importView().items.slice(0, 1),
        unreadable: 2,
      }),
    }),
  );
  expect(
    screen.getByRole("dialog", { name: "Import 1 file" }),
  ).toHaveTextContent("2 items could not be read.");
});
