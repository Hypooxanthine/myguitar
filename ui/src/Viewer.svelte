<!-- The viewer: the Open score, one page at a time, fit to its area. -->
<script lang="ts">
  import { onDestroy } from "svelte";
  import type { Action, ViewerView } from "./backend";
  import { type PageCommand, ownsKey, pageShortcut } from "./shortcuts";

  /** How long the area keeps a new size before its page is asked again. */
  const SETTLE_MS = 150;
  /** The largest side the backend renders (`Size::MAX` in the core). */
  const MAX_SIDE = 4096;

  let { view, act }: { view: ViewerView; act: (action: Action) => void } =
    $props();

  /** A rendered page: where to get it and what it shows. */
  type Shot = { src: string; alt: string };

  /** The area's size in device pixels, once known and settled. */
  let size = $state<{ width: number; height: number } | null>(null);
  let shown = $state<Shot | null>(null);
  /** The address of a page that failed to arrive. */
  let failed = $state<string | null>(null);
  let settling: ReturnType<typeof setTimeout> | undefined;
  onDestroy(() => clearTimeout(settling));

  let score = $derived(view.score);
  /** Null without a readable open score. */
  let pages = $derived(score?.pages ?? null);

  /** The page to show, rendered at the size of the area. */
  let wanted = $derived.by((): Shot | null => {
    if (!score || pages === null || !size) return null;
    const { width, height } = size;
    return {
      src: `http://score.localhost/${score.id}/${score.page}?width=${width}&height=${height}`,
      alt: `${score.title}, page ${score.page} of ${pages}`,
    };
  });

  function devicePixels(css: number): number {
    const pixels = Math.round(css * window.devicePixelRatio);
    return Math.min(MAX_SIDE, Math.max(1, pixels));
  }

  /** Follows the size of the page area. The first size counts at once; a
   * resize waits until it settles, so as not to render every step. */
  function measure(area: HTMLElement) {
    const observer = new ResizeObserver(([entry]) => {
      const { width, height } = entry.contentRect;
      if (width <= 0 || height <= 0) return;
      const next = { width: devicePixels(width), height: devicePixels(height) };
      clearTimeout(settling);
      if (size === null) size = next;
      else settling = setTimeout(() => (size = next), SETTLE_MS);
    });
    observer.observe(area);
    return () => observer.disconnect();
  }

  function enabled(command: PageCommand): boolean {
    if (!score || pages === null) return false;
    const back =
      command.type === "firstPage" || command.type === "previousPage";
    return back ? score.page > 1 : score.page < pages;
  }

  /** A shortcut acts as a click on its button: same action, and nothing
   * when the button is disabled. */
  function onkeydown(event: KeyboardEvent) {
    if (event.defaultPrevented || ownsKey(event.target, event.key)) return;
    const command = pageShortcut(event);
    if (!command) return;
    event.preventDefault();
    if (enabled(command)) act(command);
  }

  const BUTTONS: [PageCommand["type"], string, string][] = [
    ["firstPage", "First page", "⏮"],
    ["previousPage", "Previous page", "‹"],
    ["nextPage", "Next page", "›"],
    ["lastPage", "Last page", "⏭"],
  ];
</script>

<svelte:window {onkeydown} />

<section class="viewer" aria-label="Viewer">
  {#if !score}
    <h1>Viewer</h1>
    <p class="empty">Open a score from the Library.</p>
  {:else}
    <header class="bar">
      <h1>{score.title}</h1>
      {#if pages !== null}
        <div class="turns">
          {#each BUTTONS as [type, label, glyph] (type)}
            {#if type === "nextPage"}
              <p class="position" role="status">
                <span class="visually-hidden">
                  Page {score.page} of {pages}
                </span>
                <span aria-hidden="true">{score.page} / {pages}</span>
              </p>
            {/if}
            <button
              aria-label={label}
              title={label}
              disabled={!enabled({ type })}
              onclick={() => act({ type })}
            >
              {glyph}
            </button>
          {/each}
        </div>
      {/if}
    </header>
    {#if pages === null}
      <p class="error" role="alert">
        This score cannot be shown: {score.problem}
      </p>
    {:else}
      <div class="area" {@attach measure}>
        {#if shown}
          <img class="page" src={shown.src} alt={shown.alt} />
        {/if}
        {#if wanted && wanted.src !== shown?.src}
          <!-- Fetched out of sight: the page shown stays until it arrives. -->
          <img
            hidden
            src={wanted.src}
            alt=""
            onload={() => (shown = wanted)}
            onerror={() => (failed = wanted?.src ?? null)}
          />
          {#if failed === wanted.src}
            <p class="error failure" role="alert">This page cannot be shown.</p>
          {/if}
        {/if}
      </div>
    {/if}
  {/if}
</section>

<style>
  .viewer {
    display: flex;
    flex-direction: column;
    gap: 12px;
    height: 100%;
  }

  h1 {
    margin: 0;
    font-size: 1.25rem;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .empty {
    color: var(--muted);
  }

  .bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
  }

  .turns {
    display: flex;
    align-items: center;
    gap: 4px;
    flex: none;
  }

  .turns button {
    min-width: 36px;
    font-size: 1.1rem;
  }

  .position {
    margin: 0 8px;
    min-width: 4.5em;
    text-align: center;
    font-variant-numeric: tabular-nums;
  }

  .area {
    position: relative;
    flex: 1;
    min-height: 0;
    display: grid;
    place-items: center;
  }

  .page {
    max-width: 100%;
    max-height: 100%;
    background: #fff;
    box-shadow: var(--shadow);
  }

  .failure {
    position: absolute;
    inset: auto 0 0;
    text-align: center;
  }

  .visually-hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
</style>
