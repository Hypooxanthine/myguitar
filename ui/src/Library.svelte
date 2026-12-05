<!-- The library: import, filter by search and tags, select scores and act
     on them. -->
<script lang="ts">
  import { onMount, tick, untrack } from "svelte";
  import type {
    LibraryAction,
    LibraryView,
    Order,
    PartView,
    ScoreView,
    SelectMode,
    TagOrder,
    TagView,
  } from "./backend";
  import ImportDialog from "./ImportDialog.svelte";
  import Menu, { type MenuItem } from "./Menu.svelte";
  import Modal from "./Modal.svelte";
  import type { Platform } from "./platform";
  import { held, ownsKey, typesText } from "./shortcuts";
  import TagInput from "./TagInput.svelte";

  let {
    view,
    act,
    platform,
  }: {
    view: LibraryView;
    act: (action: LibraryAction) => Promise<void>;
    platform: Platform;
  } = $props();

  /** The dialog open over the list, if any. */
  type Dialog =
    | { kind: "rename"; score: ScoreView }
    | { kind: "tags"; score: ScoreView; tags: string[] }
    | { kind: "delete"; scores: ScoreView[] }
    | { kind: "reimport"; scores: ScoreView[] }
    | { kind: "untag"; scores: ScoreView[] }
    | { kind: "addTags"; count: number; tags: string[] }
    | { kind: "renameTag"; tag: string }
    | { kind: "deleteTag"; tag: string };

  let dialog = $state<Dialog | null>(null);
  let menu = $state<{
    label: string;
    x: number;
    y: number;
    items: MenuItem[];
  } | null>(null);
  let dragging = $state(false);
  /** The text field, kept here so that a slow reply never undoes typing. */
  let search = $state(untrack(() => view.search));
  /** The text typed in a rename dialog. */
  let draft = $state("");
  /** The score last focused in the list; the selection itself is the view's. */
  let focused = $state<number | null>(null);
  let list = $state<HTMLElement>();
  let searchField = $state<HTMLInputElement>();
  /** The score column, the only place that takes dropped files. */
  let column = $state<HTMLElement>();

  let readOnly = $derived(view.broken !== null);
  let known = $derived(view.tags.map((tag) => tag.name));
  let anySelected = $derived(view.tags.some((tag) => tag.selected));
  /** Where the tags that no shown score carries start: the view sends them last. */
  let uncounted = $derived(
    view.tags.findIndex((tag) => !tag.selected && tag.count === 0),
  );
  let selected = $derived(view.scores.filter((score) => score.selected));
  let selectedCount = $derived(selected.length);
  /** The score the list's single tab stop is on: the focused one if shown. */
  let current = $derived(
    view.scores.find((score) => score.id === focused) ?? view.scores[0],
  );

  onMount(() => {
    let stop: (() => void) | undefined;
    let gone = false;
    platform
      .onDrag((drag) => {
        const inside = drag.type !== "leave" && inColumn(drag.x, drag.y);
        dragging = drag.type === "over" && inside;
        if (
          drag.type === "drop" &&
          inside &&
          drag.paths.length > 0 &&
          !readOnly
        ) {
          act({ type: "prepareImport", paths: drag.paths });
        }
      })
      .then((unlisten) => {
        if (gone) unlisten();
        else stop = unlisten;
      });
    return () => {
      gone = true;
      stop?.();
    };
  });

  function inColumn(x: number, y: number): boolean {
    const box = column!.getBoundingClientRect();
    return x >= box.left && x < box.right && y >= box.top && y < box.bottom;
  }

  async function importFrom(pick: () => Promise<string[]>) {
    const paths = await pick();
    if (paths.length > 0) await act({ type: "prepareImport", paths });
  }

  function close() {
    dialog = null;
  }

  /** Closes the dialog and acts. A renamed score that moves in the order,
   * or a deleted one, drops the focus: it goes back to the list. */
  async function finish(action: LibraryAction) {
    dialog = null;
    await act(action);
    await tick();
    if (document.activeElement === document.body && current) {
      focusScore(current);
    }
  }

  function openRename(score: ScoreView) {
    draft = score.title;
    dialog = { kind: "rename", score };
  }

  function openTagRename(tag: string) {
    draft = tag;
    dialog = { kind: "renameTag", tag };
  }

  /** Whether the menu of `score` acts on several selected scores. */
  function onSeveral(score: ScoreView): boolean {
    return score.selected && selectedCount > 1;
  }

  /** The scores the menu of `score` acts on. */
  function targets(score: ScoreView): ScoreView[] {
    return onSeveral(score) ? selected : [score];
  }

  /** “Title” for one score, “N scores” for several. */
  function naming(scores: ScoreView[]): string {
    return scores.length === 1
      ? `“${scores[0].title}”`
      : `${scores.length} scores`;
  }

  /** What acts on one score only is disabled when the menu acts on several. */
  function scoreItems(score: ScoreView): MenuItem[] {
    const one = onSeveral(score) ? { disabled: true } : {};
    const several = onSeveral(score) ? ` ${selectedCount} scores` : "";
    return [
      {
        label: "Open",
        shortcut: "Enter",
        ...one,
        onselect: () => openScore(score),
      },
      {
        label: "Open in default app",
        ...one,
        onselect: () => openScore(score, "openInDefaultApp"),
      },
      {
        label: "Rename",
        shortcut: "F2",
        ...one,
        onselect: () => openRename(score),
      },
      {
        label: "Edit tags",
        ...one,
        onselect: () =>
          (dialog = { kind: "tags", score, tags: [...score.tags] }),
      },
      {
        label: `Add tags${onSeveral(score) ? ` to ${selectedCount} scores` : ""}`,
        disabled: !onSeveral(score),
        onselect: () => {
          draft = "";
          dialog = { kind: "addTags", count: selectedCount, tags: [] };
        },
      },
      {
        label: onSeveral(score)
          ? `Remove all tags from ${selectedCount} scores`
          : "Remove all tags",
        disabled: targets(score).every((target) => target.tags.length === 0),
        onselect: () => (dialog = { kind: "untag", scores: targets(score) }),
      },
      {
        label: `Reimport${several}`,
        onselect: () => (dialog = { kind: "reimport", scores: targets(score) }),
      },
      {
        label: "Show source in Explorer",
        ...one,
        onselect: () => act({ type: "revealSource", id: score.id }),
      },
      {
        label: `Delete${several}`,
        shortcut: "Del",
        onselect: () => (dialog = { kind: "delete", scores: targets(score) }),
      },
    ];
  }

  function tagItems(tag: TagView): MenuItem[] {
    return [
      { label: "Rename", onselect: () => openTagRename(tag.name) },
      {
        label: "Delete",
        onselect: () => (dialog = { kind: "deleteTag", tag: tag.name }),
      },
    ];
  }

  /** Opens a menu at the pointer, or under the element from the keyboard. */
  function showMenu(event: MouseEvent, label: string, items: MenuItem[]) {
    event.preventDefault();
    let { clientX: x, clientY: y } = event;
    if (x === 0 && y === 0) {
      const box = (event.currentTarget as HTMLElement).getBoundingClientRect();
      x = box.left;
      y = box.bottom;
    }
    menu = { label, x, y, items };
  }

  function select(score: ScoreView, mode: SelectMode) {
    act({ type: "select", id: score.id, mode });
  }

  /** Ctrl adds to the selection, Shift selects up to the anchor. */
  function onScoreClick(event: MouseEvent, score: ScoreView) {
    const ctrl = event.ctrlKey || event.metaKey;
    if (event.shiftKey) select(score, ctrl ? "addRange" : "range");
    else select(score, ctrl ? "toggle" : "replace");
  }

  /** As in the file explorer, the menu acts on the selection when the score
   * is part of it, else on the score alone. */
  function onScoreMenu(event: MouseEvent, score: ScoreView) {
    if (readOnly) return;
    if (!score.selected) select(score, "replace");
    const label = onSeveral(score) ? `${selectedCount} scores` : score.title;
    showMenu(event, label, scoreItems(score));
  }

  function onListClick(event: MouseEvent) {
    if (event.target === list) act({ type: "clearSelection" });
  }

  function focusScore(score: ScoreView) {
    focused = score.id;
    list?.querySelector<HTMLElement>(`[data-id="${score.id}"]`)?.focus();
  }

  /** Opens a score, in the viewer unless said otherwise. In the last opened
   * order it moves to the top: the focus follows it, as the page may drop
   * the focus of a moved element. */
  async function openScore(
    score: ScoreView,
    type: "openScore" | "openInDefaultApp" = "openScore",
  ) {
    await act({ type, id: score.id });
    await tick();
    focusScore(score);
  }

  /** The keys of a multiple-selection list, as in the file explorer. */
  function onListKey(event: KeyboardEvent) {
    const scores = view.scores;
    if (!current) return;
    const ctrl = event.ctrlKey || event.metaKey;
    const at = scores.indexOf(current);
    const moves: Record<string, number> = {
      ArrowDown: Math.min(at + 1, scores.length - 1),
      ArrowUp: Math.max(at - 1, 0),
      Home: 0,
      End: scores.length - 1,
    };
    const single = selectedCount <= 1;
    if (event.key in moves) {
      const target = scores[moves[event.key]];
      focusScore(target);
      if (!ctrl) select(target, event.shiftKey ? "range" : "replace");
    } else if (ctrl && event.key.toLowerCase() === "a") {
      act({ type: "selectAll" });
    } else if (ctrl && event.key === " ") {
      select(current, "toggle");
    } else if (event.key === "Escape" && selectedCount > 0) {
      act({ type: "clearSelection" });
    } else if (event.key === "Enter" && single) {
      openScore(current);
    } else if (event.key === "F2" && single && !readOnly) {
      openRename(current);
    } else if (event.key === "Delete" && selectedCount > 0 && !readOnly) {
      dialog = { kind: "delete", scores: selected };
    } else {
      return;
    }
    event.preventDefault();
  }

  /** Text typed out of a text field goes to the search, at its end. The
   * key is not prevented: the WebView then types it in the search. */
  function onWindowKey(event: KeyboardEvent) {
    if (event.defaultPrevented || !typesText(event)) return;
    if (held() || ownsKey(event.target, event.key)) return;
    const end = search.length;
    searchField!.focus();
    searchField!.setSelectionRange(end, end);
  }

  /** What a confirmation dialog says and does. */
  function confirmation(open: Dialog) {
    switch (open.kind) {
      case "delete":
        return {
          title: open.scores.length === 1 ? "Delete score" : "Delete scores",
          text:
            `Delete ${naming(open.scores)} from the library? ` +
            (open.scores.length === 1
              ? "The original file is kept."
              : "The original files are kept."),
          button: "Delete",
          action: { type: "deleteSelected" } as const,
        };
      case "reimport":
        return {
          title:
            open.scores.length === 1 ? "Reimport score" : "Reimport scores",
          text:
            open.scores.length === 1
              ? `Replace the PDF of ${naming(open.scores)} with the current content of its source? Its title and tags are kept.`
              : `Replace the PDFs of ${naming(open.scores)} with the current content of their sources? Their titles and tags are kept.`,
          button: "Reimport",
          action: { type: "reimportSelected" } as const,
        };
      case "untag":
        return {
          title: "Remove all tags",
          text:
            `Remove all tags from ${naming(open.scores)}? ` +
            (open.scores.length === 1
              ? "The score is kept."
              : "The scores are kept."),
          button: "Remove",
          action: { type: "removeAllTagsSelected" } as const,
        };
      case "deleteTag":
        return {
          title: "Delete tag",
          text: `Remove the tag “${open.tag}” from every score? No score is deleted.`,
          button: "Delete",
          action: { type: "deleteTag", tag: open.tag } as const,
        };
      default:
        return null;
    }
  }
</script>

<svelte:window onkeydown={onWindowKey} />

<!-- A text, with <mark> where the search is found. -->
{#snippet marked(
  parts: PartView[],
)}{#each parts as part, i (i)}{#if part.marked}<mark>
        {part.text}
      </mark>{:else}{part.text}{/if}{/each}{/snippet}

<section class="library" aria-label="Library">
  <h1>Library</h1>

  {#if view.broken}
    <p class="error banner" role="alert">
      The library is read-only: {view.broken}. Fix or restore library.json in {view.location},
      then restart myguitar.
    </p>
  {/if}
  {#if view.notice}
    <p class="notice banner" role="status">
      {view.notice}
      <button onclick={() => act({ type: "dismissNotice" })}>Dismiss</button>
    </p>
  {/if}

  <div class="columns">
    <aside class="filter" aria-label="Filter">
      <div class="search">
        <svg viewBox="0 0 24 24" aria-hidden="true">
          <circle cx="11" cy="11" r="6.5" />
          <path d="m16 16 4.5 4.5" />
        </svg>
        <input
          type="search"
          bind:this={searchField}
          aria-label="Search titles and tags"
          placeholder="Search titles and tags"
          bind:value={search}
          oninput={() => act({ type: "setSearch", text: search })}
        />
      </div>
      {#if view.tags.length > 0}
        <div class="tag-actions">
          <button
            disabled={!anySelected}
            onclick={() => act({ type: "clearTags" })}
          >
            Clear
          </button>
          <label class="order">
            Order
            <select
              aria-label="Tag order"
              value={view.tagOrder}
              onchange={(event) =>
                act({
                  type: "setTagOrder",
                  order: event.currentTarget.value as TagOrder,
                })}
            >
              <option value="name">Name</option>
              <option value="scores">Scores</option>
            </select>
          </label>
        </div>
        <div class="tag-list" role="group" aria-label="Tags">
          {#each view.tags as tag, index (tag.name)}
            {#if index > 0 && index === uncounted}
              <hr aria-hidden="true" />
            {/if}
            <button
              class="tag"
              class:uncounted={!tag.selected && tag.count === 0}
              aria-pressed={tag.selected}
              onclick={() => act({ type: "toggleTag", tag: tag.name })}
              oncontextmenu={(event) =>
                readOnly
                  ? undefined
                  : showMenu(event, `Tag ${tag.name}`, tagItems(tag))}
            >
              <span class="name">{tag.name}</span>
              <span class="count">{tag.count}</span>
            </button>
          {/each}
        </div>
      {/if}
    </aside>

    <div
      class="column"
      role="region"
      aria-label="Score list"
      bind:this={column}
    >
      <div class="toolbar">
        {#if view.total > 0}
          <p class="summary">{view.scores.length} of {view.total} scores</p>
          <label class="order">
            Order
            <select
              value={view.order}
              onchange={(event) =>
                act({
                  type: "setOrder",
                  order: event.currentTarget.value as Order,
                })}
            >
              <option value="title">Title</option>
              <option value="lastOpened">Last opened</option>
            </select>
          </label>
        {/if}
        <button
          class="primary"
          disabled={readOnly}
          onclick={() => importFrom(platform.pickFiles)}
        >
          Import files
        </button>
        <button
          disabled={readOnly}
          onclick={() => importFrom(platform.pickFolders)}
        >
          Import folders
        </button>
      </div>
      {#if view.total === 0}
        <!-- Read-only, it may only seem empty: the banner says why. -->
        {#if !readOnly}
          <p class="empty zone">
            Your library is empty. Import PDF files, or drop files and folders
            here.
          </p>
        {/if}
      {:else}
        {#if view.scores.length === 0}
          <p class="empty none">No score matches.</p>
        {/if}
        <!-- svelte-ignore a11y_click_events_have_key_events: the keys are on the list -->
        <ul
          class="scores"
          role="listbox"
          aria-label="Scores"
          aria-multiselectable="true"
          tabindex="-1"
          bind:this={list}
          onclick={onListClick}
          onkeydown={onListKey}
        >
          {#each view.scores as score (score.id)}
            <li
              role="option"
              aria-selected={score.selected}
              aria-labelledby="score-{score.id}"
              tabindex={score === current ? 0 : -1}
              data-id={score.id}
              onfocus={() => (focused = score.id)}
              onclick={(event) => onScoreClick(event, score)}
              ondblclick={() => openScore(score)}
              oncontextmenu={(event) => onScoreMenu(event, score)}
            >
              <span class="title" id="score-{score.id}">
                <span class="text" title={score.title}>
                  {@render marked(score.markedTitle)}
                </span>
                {#if score.missing}<span class="missing">
                    Missing file
                  </span>{/if}
              </span>
              <span class="tags">
                {#each score.markedTags as tag, i (i)}{#if i > 0}{" · "}{/if}{@render marked(
                    tag,
                  )}{/each}
              </span>
              <!-- For the mouse: from the keyboard, the context menu key opens
                   the same menu. -->
              <button
                class="more"
                title="Actions"
                aria-hidden="true"
                tabindex="-1"
                disabled={readOnly}
                onclick={(event) => {
                  event.stopPropagation();
                  onScoreMenu(event, score);
                }}
              >
                ⋯
              </button>
            </li>
          {/each}
        </ul>
      {/if}
      {#if dragging && !readOnly}
        <div class="drop" aria-hidden="true">Drop to import</div>
      {/if}
    </div>
  </div>

  <footer>
    <p class="location">Stored in {view.location}</p>
    <p role="status">
      {#if selectedCount > 0}
        {selectedCount} {selectedCount === 1 ? "score" : "scores"} selected
      {/if}
    </p>
  </footer>
</section>

{#if menu}
  <Menu {...menu} onclose={() => (menu = null)} />
{/if}

{#if view.import}
  <ImportDialog plan={view.import} {known} {act} />
{:else if view.merge}
  {@const merge = view.merge}
  <Modal title="Merge tags" onclose={() => act({ type: "cancelMerge" })}>
    <p>
      “{merge.into}” already exists. Merge “{merge.from}” into “{merge.into}”?
    </p>
    <div class="buttons">
      <button onclick={() => act({ type: "cancelMerge" })}>Cancel</button>
      <button class="primary" onclick={() => act({ type: "confirmMerge" })}>
        Merge
      </button>
    </div>
  </Modal>
{:else if dialog?.kind === "rename" || dialog?.kind === "renameTag"}
  {@const current = dialog}
  <Modal
    title={current.kind === "rename" ? "Rename score" : "Rename tag"}
    onclose={close}
  >
    <form
      onsubmit={(event) => {
        event.preventDefault();
        finish(
          current.kind === "rename"
            ? { type: "renameScore", id: current.score.id, title: draft }
            : { type: "renameTag", from: current.tag, to: draft },
        );
      }}
    >
      <label>
        {current.kind === "rename" ? "Title" : "Name"}
        <input
          bind:value={draft}
          maxlength={current.kind === "rename" ? 200 : 40}
          data-autofocus
        />
      </label>
      <div class="buttons">
        <button type="button" onclick={close}>Cancel</button>
        <button class="primary" disabled={draft.trim() === ""}>Rename</button>
      </div>
    </form>
  </Modal>
{:else if dialog?.kind === "tags"}
  {@const current = dialog}
  <Modal title="Tags of “{current.score.title}”" onclose={close}>
    <TagInput
      label="Tags"
      tags={current.tags}
      {known}
      onchange={(tags) => (current.tags = tags)}
    />
    <div class="buttons">
      <button onclick={close}>Cancel</button>
      <button
        class="primary"
        onclick={() =>
          finish({
            type: "setScoreTags",
            id: current.score.id,
            tags: current.tags,
          })}
      >
        Save
      </button>
    </div>
  </Modal>
{:else if dialog?.kind === "addTags"}
  {@const current = dialog}
  <Modal title="Add tags to {current.count} scores" onclose={close}>
    <TagInput
      label="Tags"
      tags={current.tags}
      {known}
      onchange={(tags) => (current.tags = tags)}
      bind:text={draft}
    />
    <div class="buttons">
      <button onclick={close}>Cancel</button>
      <button
        class="primary"
        disabled={current.tags.length === 0 && draft.trim() === ""}
        onclick={() => finish({ type: "addTagsSelected", tags: current.tags })}
      >
        Add
      </button>
    </div>
  </Modal>
{:else if dialog}
  {@const confirm = confirmation(dialog)}
  {#if confirm}
    <Modal title={confirm.title} onclose={close}>
      <p>{confirm.text}</p>
      <div class="buttons">
        <button onclick={close}>Cancel</button>
        <button class="primary" onclick={() => finish(confirm.action)}>
          {confirm.button}
        </button>
      </div>
    </Modal>
  {/if}
{/if}

<style>
  .library {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: 10px;
    /* Fills the window: only the score list and the tags scroll. */
    height: 100%;
  }

  h1 {
    margin-bottom: 2px;
  }

  .banner {
    display: flex;
    align-items: center;
    gap: 12px;
    margin: 0;
    padding: 8px 8px 8px 14px;
    border-radius: var(--radius);
    animation: rise 200ms var(--ease);
  }

  .error.banner {
    background: var(--error-soft);
    padding: 10px 14px;
  }

  .notice {
    background: var(--selected-soft);
    border: 1px solid color-mix(in srgb, var(--selected) 35%, transparent);
  }

  .notice button {
    margin-left: auto;
    padding: 3px 10px;
  }

  .columns {
    display: grid;
    grid-template-columns: 240px minmax(0, 1fr);
    gap: 20px;
    flex: 1;
    min-height: 0;
  }

  .filter,
  .column {
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-height: 0;
  }

  .column {
    position: relative;
  }

  .toolbar,
  .tag-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }

  .search {
    position: relative;
  }

  .search svg {
    position: absolute;
    left: 10px;
    top: 50%;
    width: 16px;
    height: 16px;
    transform: translateY(-50%);
    fill: none;
    stroke: var(--muted);
    stroke-width: 2;
    stroke-linecap: round;
    pointer-events: none;
  }

  .search input {
    width: 100%;
    padding-left: 34px;
  }

  .tag-actions > button {
    padding: 2px 10px;
    font-size: 0.9rem;
  }

  .tag-list {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-height: 0;
    /* A scrollbar only when the tags overflow. */
    overflow-y: auto;
  }

  .tag-list > hr {
    flex-shrink: 0;
    width: 100%;
    margin: 4px 0;
    border: none;
    border-top: 1px solid var(--border);
  }

  .tag {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-shrink: 0;
    padding: 5px 10px;
    text-align: left;
    font-size: 0.9rem;
  }

  /* Scoped styles outweigh the global pressed look: leave selected tags to it. */
  .tag:not([aria-pressed="true"]) {
    border-color: transparent;
    background: transparent;
  }

  .tag:not([aria-pressed="true"]):hover:not(:disabled) {
    background: var(--button-hover);
  }

  /* Faded but still clickable: the count already says 0. */
  .tag.uncounted {
    color: var(--muted);
  }

  .tag .name {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .count {
    display: inline-block;
    min-width: 1.2em;
    padding: 0 5px;
    border-radius: 999px;
    background: color-mix(in srgb, currentColor 12%, transparent);
    font-size: 0.8em;
    text-align: center;
  }

  .summary {
    margin: 0 auto 0 0;
    font-size: 0.85rem;
  }

  .order {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 0.85rem;
  }

  .scores {
    list-style: none;
    padding: 4px;
    margin: 0;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 12px;
    box-shadow: var(--shadow);
    min-height: 0;
    overflow-y: auto;
    /* Shift+click selects scores, not text. */
    user-select: none;
  }

  .scores:empty {
    display: none;
  }

  .scores:focus {
    outline: none;
  }

  .scores li {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 0 4px 0 10px;
    border-radius: 7px;
    cursor: default;
    transition: background-color 100ms;
  }

  .scores li + li {
    margin-top: 1px;
  }

  /* Every other row is tinted, to follow a row across the wide list. Hover
     and selection, declared after, win over it. */
  .scores li:nth-child(even) {
    background: color-mix(in srgb, var(--fg) 4%, var(--surface));
  }

  .scores li:hover {
    background: var(--button-hover);
  }

  .scores li[aria-selected="true"],
  .scores li[aria-selected="true"] .tags {
    background: var(--selected);
    color: var(--selected-fg);
  }

  .scores li:focus-visible {
    outline-offset: -2px;
  }

  .title {
    display: flex;
    align-items: center;
    flex: 1 1 auto;
    min-width: 0;
    padding: 8px 0;
    font-weight: 500;
  }

  /* Where the search is found. No weight change: the width stays. */
  mark {
    background: color-mix(in srgb, var(--accent) 35%, transparent);
    color: inherit;
    border-radius: 2px;
  }

  .scores li[aria-selected="true"] mark {
    background: rgb(255 255 255 / 0.3);
  }

  .title .text,
  .tags {
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  /* Tags give up their room before the title does. */
  .tags {
    flex: 0 1000 auto;
    font-size: 0.85rem;
    text-align: right;
  }

  .tags,
  .summary,
  .location,
  .empty {
    color: var(--muted);
  }

  .missing {
    flex-shrink: 0;
    margin-left: 8px;
    padding: 1px 6px;
    border-radius: 4px;
    color: var(--error);
    background: var(--error-soft);
    font-size: 0.8em;
    font-weight: 400;
  }

  .more {
    border: none;
    background: none;
    padding: 2px 8px;
    color: inherit;
    opacity: 0.35;
    transition: opacity 120ms;
  }

  li:hover .more,
  li[aria-selected="true"] .more {
    opacity: 1;
  }

  .more:hover:not(:disabled) {
    background: color-mix(in srgb, currentColor 14%, transparent);
  }

  .empty {
    margin: 0;
  }

  .none {
    padding: 24px;
    text-align: center;
  }

  .zone {
    display: grid;
    place-items: center;
    flex: 1;
    min-height: 180px;
    padding: 24px;
    text-align: center;
    border: 2px dashed var(--border);
    border-radius: 12px;
  }

  footer {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    margin-top: auto;
    padding-top: 4px;
    font-size: 0.8rem;
    color: var(--muted);
  }

  footer p {
    margin: 0;
  }

  .location {
    overflow-wrap: anywhere;
  }

  .drop {
    position: absolute;
    inset: -4px;
    display: grid;
    place-items: center;
    font-size: 1.4rem;
    font-weight: 600;
    color: var(--selected);
    border: 3px dashed var(--selected);
    border-radius: 14px;
    background: color-mix(in srgb, var(--bg) 88%, transparent);
    backdrop-filter: blur(2px);
    animation: fade 120ms ease-out;
  }

  .buttons {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 16px;
  }

  form label {
    display: flex;
    flex-direction: column;
    gap: 4px;
    color: var(--muted);
    font-size: 0.9rem;
  }

  form input {
    color: var(--fg);
    font-size: 1rem;
  }
</style>
