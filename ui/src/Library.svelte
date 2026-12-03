<!-- The library: import, filter by search and tags, act on scores. -->
<script lang="ts">
  import { onMount, untrack } from "svelte";
  import type {
    LibraryAction,
    LibraryView,
    Match,
    ScoreView,
    TagView,
  } from "./backend";
  import ImportDialog from "./ImportDialog.svelte";
  import Menu, { type MenuItem } from "./Menu.svelte";
  import Modal from "./Modal.svelte";
  import type { Platform } from "./platform";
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
    | { kind: "delete"; score: ScoreView }
    | { kind: "reimport"; score: ScoreView }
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

  let readOnly = $derived(view.broken !== null);
  let known = $derived(view.tags.map((tag) => tag.name));
  let anySelected = $derived(view.tags.some((tag) => tag.selected));

  onMount(() => {
    let stop: (() => void) | undefined;
    let gone = false;
    platform
      .onDrag((drag) => {
        dragging = drag.type === "enter";
        if (drag.type === "drop" && drag.paths.length > 0 && !readOnly) {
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

  async function importFrom(pick: () => Promise<string[]>) {
    const paths = await pick();
    if (paths.length > 0) await act({ type: "prepareImport", paths });
  }

  function close() {
    dialog = null;
  }

  async function finish(action: LibraryAction) {
    dialog = null;
    await act(action);
  }

  function openRename(score: ScoreView) {
    draft = score.title;
    dialog = { kind: "rename", score };
  }

  function openTagRename(tag: string) {
    draft = tag;
    dialog = { kind: "renameTag", tag };
  }

  function scoreItems(score: ScoreView): MenuItem[] {
    return [
      {
        label: "Open",
        shortcut: "Enter",
        onselect: () => act({ type: "openScore", id: score.id }),
      },
      { label: "Rename", shortcut: "F2", onselect: () => openRename(score) },
      {
        label: "Edit tags",
        onselect: () =>
          (dialog = { kind: "tags", score, tags: [...score.tags] }),
      },
      {
        label: "Reimport",
        onselect: () => (dialog = { kind: "reimport", score }),
      },
      {
        label: "Show source in Explorer",
        onselect: () => act({ type: "revealSource", id: score.id }),
      },
      {
        label: "Delete",
        shortcut: "Del",
        onselect: () => (dialog = { kind: "delete", score }),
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

  /** Mouse clicks have a count; keyboard and assistive clicks do not. */
  function onTitleClick(event: MouseEvent, score: ScoreView) {
    if (event.detail === 0) act({ type: "openScore", id: score.id });
  }

  function onTitleKey(event: KeyboardEvent, score: ScoreView) {
    if (event.key === "F2" && !readOnly) {
      event.preventDefault();
      openRename(score);
    } else if (event.key === "Delete" && !readOnly) {
      event.preventDefault();
      dialog = { kind: "delete", score };
    }
  }

  /** What a confirmation dialog says and does. */
  function confirmation(open: Dialog) {
    switch (open.kind) {
      case "delete":
        return {
          title: "Delete score",
          text: `Delete “${open.score.title}” from the library? The original file is kept.`,
          button: "Delete",
          action: { type: "deleteScore", id: open.score.id } as const,
        };
      case "reimport":
        return {
          title: "Reimport score",
          text: `Replace the PDF of “${open.score.title}” with the current content of its source? Its title and tags are kept.`,
          button: "Reimport",
          action: { type: "reimportScore", id: open.score.id } as const,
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

  function setMatch(mode: Match) {
    act({ type: "setMatch", mode });
  }
</script>

<section class="library" aria-label="Library">
  <h1>Library</h1>

  {#if view.broken}
    <p class="error" role="alert">
      The library is read-only: {view.broken}. Fix or restore library.json in {view.location},
      then restart myguitar.
    </p>
  {/if}
  {#if view.notice}
    <p class="notice" role="status">
      {view.notice}
      <button onclick={() => act({ type: "dismissNotice" })}>Dismiss</button>
    </p>
  {/if}

  <div class="toolbar">
    <button disabled={readOnly} onclick={() => importFrom(platform.pickFiles)}>
      Import files
    </button>
    <button
      disabled={readOnly}
      onclick={() => importFrom(platform.pickFolders)}
    >
      Import folders
    </button>
    <input
      type="search"
      aria-label="Search titles"
      placeholder="Search titles"
      bind:value={search}
      oninput={() => act({ type: "setSearch", text: search })}
    />
  </div>

  {#if view.tags.length > 0}
    <div class="filter">
      <fieldset class="match">
        <legend>Match</legend>
        <label>
          <input
            type="radio"
            name="match"
            checked={view.mode === "all"}
            onchange={() => setMatch("all")}
          />
          All tags
        </label>
        <label>
          <input
            type="radio"
            name="match"
            checked={view.mode === "any"}
            onchange={() => setMatch("any")}
          />
          Any tag
        </label>
      </fieldset>
      <button
        disabled={!anySelected}
        onclick={() => act({ type: "clearTags" })}
      >
        Clear
      </button>
    </div>
    <div class="chips" role="group" aria-label="Tags">
      {#each view.tags as tag (tag.name)}
        <button
          class="chip"
          aria-pressed={tag.selected}
          onclick={() => act({ type: "toggleTag", tag: tag.name })}
          oncontextmenu={(event) =>
            readOnly
              ? undefined
              : showMenu(event, `Tag ${tag.name}`, tagItems(tag))}
        >
          {tag.name} <span class="count">{tag.count}</span>
        </button>
      {/each}
    </div>
  {/if}

  {#if view.total === 0}
    <p class="empty">
      Your library is empty. Import PDF files, or drop files and folders here.
    </p>
  {:else}
    <p class="summary">{view.scores.length} of {view.total} scores</p>
    {#if view.scores.length === 0}
      <p class="empty">No score matches.</p>
    {/if}
    <ul class="scores" aria-label="Scores">
      {#each view.scores as score (score.id)}
        <li>
          <button
            class="title"
            ondblclick={() => act({ type: "openScore", id: score.id })}
            onclick={(event) => onTitleClick(event, score)}
            onkeydown={(event) => onTitleKey(event, score)}
            oncontextmenu={(event) =>
              readOnly
                ? undefined
                : showMenu(event, score.title, scoreItems(score))}
          >
            {score.title}
            {#if score.missing}<span class="missing">Missing file</span>{/if}
          </button>
          <span class="tags">{score.tags.join(" · ")}</span>
          <button
            class="more"
            aria-label="Actions for {score.title}"
            aria-haspopup="menu"
            disabled={readOnly}
            onclick={(event) => showMenu(event, score.title, scoreItems(score))}
          >
            ⋯
          </button>
        </li>
      {/each}
    </ul>
  {/if}

  <p class="location">Stored in {view.location}</p>

  {#if dragging && !readOnly}
    <div class="drop" aria-hidden="true">Drop to import</div>
  {/if}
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
    gap: 8px;
    min-height: calc(100vh - 16px);
  }

  .toolbar,
  .filter {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }

  .toolbar input {
    flex: 1;
    min-width: 160px;
    font: inherit;
    padding: 4px 8px;
  }

  .match {
    display: flex;
    gap: 12px;
    border: none;
    padding: 0;
    margin: 0;
  }

  .match legend {
    float: left;
    margin-right: 8px;
    color: var(--muted);
  }

  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .chip {
    border-radius: 14px;
    padding: 2px 10px;
  }

  .count {
    opacity: 0.75;
    font-size: 0.85em;
  }

  .scores {
    list-style: none;
    padding: 0;
    margin: 0;
  }

  .scores li {
    display: flex;
    align-items: center;
    gap: 12px;
    border-bottom: 1px solid var(--border);
  }

  .title {
    flex: 1;
    text-align: left;
    border: none;
    background: none;
    padding: 6px 4px;
  }

  .tags,
  .summary,
  .location,
  .empty {
    color: var(--muted);
  }

  .missing {
    margin-left: 8px;
    color: var(--error);
    font-size: 0.85em;
  }

  .more {
    border: none;
    background: none;
  }

  .location {
    margin-top: auto;
    font-size: 0.85em;
  }

  .notice {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .drop {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    font-size: 1.4rem;
    border: 3px dashed var(--accent);
    background: color-mix(in srgb, var(--bg) 85%, transparent);
  }

  .buttons {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 12px;
  }
</style>
