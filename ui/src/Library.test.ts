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
const title = (name: string) =>
  within(screen.getByRole("list", { name: "Scores" })).getByRole("button", {
    name,
  });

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

test("says when no score matches the filter", () => {
  setup(libraryView({ scores: [] }));
  expect(screen.getByText("No score matches.")).toBeInTheDocument();
  expect(screen.getByText("0 of 2 scores")).toBeInTheDocument();
});

test("a missing file is shown on its score", () => {
  setup(libraryView({ scores: [score({ missing: true })] }));
  expect(title("Layla Missing file")).toBeInTheDocument();
});

test("typing searches the titles", async () => {
  const { act, user } = setup();
  await user.type(
    screen.getByRole("searchbox", { name: "Search titles" }),
    "la",
  );
  expect(act).toHaveBeenLastCalledWith({ type: "setSearch", text: "la" });
});

test("tags filter the scores, all or any of them", async () => {
  const { act, user, show } = setup();
  expect(button("Clear")).toBeDisabled();
  await user.click(button("Blues 1"));
  expect(act).toHaveBeenLastCalledWith({ type: "toggleTag", tag: "Blues" });
  await user.click(screen.getByRole("radio", { name: "Any tag" }));
  expect(act).toHaveBeenLastCalledWith({ type: "setMatch", mode: "any" });
  show(
    libraryView({
      mode: "any",
      tags: [{ name: "Blues", count: 1, selected: true }],
    }),
  );
  expect(button("Blues 1")).toHaveAttribute("aria-pressed", "true");
  await user.click(screen.getByRole("radio", { name: "All tags" }));
  expect(act).toHaveBeenLastCalledWith({ type: "setMatch", mode: "all" });
  await user.click(button("Clear"));
  expect(act).toHaveBeenLastCalledWith({ type: "clearTags" });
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

test("dropped files and folders are prepared for import", async () => {
  const { act, fake, unmount } = setup();
  await vi.waitFor(() => expect(fake.platform.onDrag).toHaveBeenCalled());
  fake.drag({ type: "enter" });
  expect(await screen.findByText("Drop to import")).toBeInTheDocument();
  fake.drag({ type: "leave" });
  await vi.waitFor(() =>
    expect(screen.queryByText("Drop to import")).toBeNull(),
  );
  fake.drag({ type: "drop", paths: [] });
  expect(act).not.toHaveBeenCalled();
  fake.drag({ type: "drop", paths: ["C:\\In", "C:\\x.pdf"] });
  expect(act).toHaveBeenCalledWith({
    type: "prepareImport",
    paths: ["C:\\In", "C:\\x.pdf"],
  });
  unmount();
  expect(fake.stopped).toBe(true);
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
  expect(button("Actions for Layla")).toBeDisabled();
  await fireEvent.contextMenu(title("Layla"));
  await fireEvent.contextMenu(button("Blues 1"));
  expect(screen.queryByRole("menu")).toBeNull();
  title("Layla").focus();
  await user.keyboard("{F2}{Delete}");
  expect(screen.queryByRole("dialog")).toBeNull();
  await vi.waitFor(() => expect(fake.platform.onDrag).toHaveBeenCalled());
  fake.drag({ type: "drop", paths: ["C:\\x.pdf"] });
  expect(act).not.toHaveBeenCalled();
});

test("the outcome of an import is shown until dismissed", async () => {
  const { act, user } = setup(libraryView({ notice: "3 scores imported" }));
  expect(screen.getByRole("status")).toHaveTextContent("3 scores imported");
  await user.click(button("Dismiss"));
  expect(act).toHaveBeenCalledWith({ type: "dismissNotice" });
});

test("a score opens on double-click or Enter, not on a single click", async () => {
  const { act, user } = setup();
  await user.click(title("Layla"));
  expect(act).not.toHaveBeenCalled();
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

test("Delete removes a score after confirmation", async () => {
  const { act, user } = setup();
  title("Layla").focus();
  await user.keyboard("{Delete}");
  const dialog = screen.getByRole("dialog", { name: "Delete score" });
  expect(dialog).toHaveTextContent("The original file is kept.");
  await user.click(within(dialog).getByRole("button", { name: "Delete" }));
  expect(act).toHaveBeenCalledWith({ type: "deleteScore", id: 1 });
});

async function chooseFromMenu(
  user: ReturnType<typeof userEvent.setup>,
  entry: string,
) {
  await user.click(button("Actions for Layla"));
  await user.click(screen.getByRole("menuitem", { name: new RegExp(entry) }));
}

test("the menu of a score offers every action", async () => {
  const { act, user } = setup();
  await chooseFromMenu(user, "Open");
  expect(act).toHaveBeenLastCalledWith({ type: "openScore", id: 1 });
  await chooseFromMenu(user, "Show source in Explorer");
  expect(act).toHaveBeenLastCalledWith({ type: "revealSource", id: 1 });
  await chooseFromMenu(user, "Reimport");
  await user.click(
    within(screen.getByRole("dialog", { name: "Reimport score" })).getByRole(
      "button",
      { name: "Reimport" },
    ),
  );
  expect(act).toHaveBeenLastCalledWith({ type: "reimportScore", id: 1 });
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
  await user.click(button("Actions for Layla"));
  const item = (name: RegExp) => screen.getByRole("menuitem", { name });
  await user.keyboard("{ArrowUp}");
  expect(item(/Delete/)).toHaveFocus();
  await user.keyboard("{ArrowDown}");
  expect(item(/Open/)).toHaveFocus();
  await user.keyboard("{End}");
  expect(item(/Delete/)).toHaveFocus();
  await user.keyboard("{Home}{ArrowDown}");
  expect(item(/Rename/)).toHaveFocus();
  await user.keyboard("x");
  expect(screen.getByRole("menu")).toBeInTheDocument();
  await user.keyboard("{Escape}");
  expect(screen.queryByRole("menu")).toBeNull();
});

test("a click elsewhere closes the menu", async () => {
  const { user } = setup();
  await user.click(button("Actions for Layla"));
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
