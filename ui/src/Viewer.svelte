<!-- The viewer: the Open score, one page at a time, at its Zoom. -->
<script lang="ts">
  import { onDestroy, tick, untrack } from "svelte";
  import { type Anchor, anchorAt, scrollToKeep } from "./anchor";
  import type { Action, Place, ViewerView, Zoom } from "./backend";
  import {
    type PageCommand,
    type ZoomCommand,
    ownsKey,
    pageShortcut,
    zoomShortcut,
  } from "./shortcuts";

  /** How long the area keeps a new size before its page is asked again. */
  const SETTLE_MS = 150;
  /** The largest side the backend renders (`Size::MAX` in the core). */
  const MAX_SIDE = 4096;
  /** The widest page a region is rendered from (`Region::MAX_PAGE_SIDE`
   * in the core). */
  const MAX_PAGE_SIDE = 32768;
  /** The Zoom ladder, in percent of Whole page: 100 is Whole page, the
   * others are `Zoom::PERCENTS` in the core. Full width falls in between,
   * wherever the page's proportions and the area put it. */
  const LADDER = [100, 125, 150, 200, 300, 400, 600, 800];
  /** The Ctrl+wheel distance of one zoom step: a mouse notch is 100 or
   * more, a touchpad pinch sends many small steps. */
  const WHEEL_STEP = 50;

  let { view, act }: { view: ViewerView; act: (action: Action) => void } =
    $props();

  /** A rendered page: where to get it and what it shows. `page` names the
   * page whatever its size. */
  type Shot = { src: string; alt: string; page: string };

  /** The area's size in CSS pixels, once known and settled. */
  let size = $state<{ width: number; height: number } | null>(null);
  let shown = $state<Shot | null>(null);
  /** The address of a page that failed to arrive. */
  let failed = $state<string | null>(null);
  let settling: ReturnType<typeof setTimeout> | undefined;
  /** Waits for the scrolling to settle before rendering the seen region. */
  let scrolling: ReturnType<typeof setTimeout> | undefined;
  onDestroy(() => {
    clearTimeout(settling);
    clearTimeout(scrolling);
  });

  /** A sharp region of a page, placed over it in the area's content, in
   * CSS pixels. `of` is the address of the whole page it refines. */
  type Sharp = {
    src: string;
    of: string;
    left: number;
    top: number;
    width: number;
    height: number;
  };
  let sharp = $state<Sharp | null>(null);
  let wantedSharp = $state<Sharp | null>(null);
  /** The width in device pixels of the whole page shown. */
  let shownPixels = 0;
  /** The width of the page shown over its height, once one arrived. */
  let aspect = $state(0);

  let area = $state<HTMLElement>();
  let pageImage = $state<HTMLImageElement>();
  /** The point of the page to keep in place once its size changes. */
  let anchor: Anchor | null = null;
  /** Where the middle button started dragging the page, if it is. */
  let grab = $state<{
    x: number;
    y: number;
    left: number;
    top: number;
  } | null>(null);

  let score = $derived(view.score);
  /** Null without a readable open score. */
  let pages = $derived(score?.pages ?? null);

  let zoom = $derived<Zoom>(score?.zoom ?? "wholePage");

  /** The page's width at Whole page in CSS pixels, once its proportions
   * are known. */
  let wholeWidth = $derived(
    size && aspect > 0 ? Math.min(size.width, size.height * aspect) : null,
  );

  /** The Zoom in percent of Whole page; Full width counts as 100 until the
   * page's proportions are known. */
  let percent = $derived.by((): number => {
    if (zoom === "wholePage") return 100;
    if (zoom !== "fullWidth") return zoom;
    return size && wholeWidth ? (size.width / wholeWidth) * 100 : 100;
  });

  /** The page's width in CSS pixels; null at Whole page, where it fits the
   * area, and until the page's proportions are known. */
  let pageWidth = $derived.by((): number | null => {
    if (!size || zoom === "wholePage") return null;
    if (zoom === "fullWidth") return size.width;
    return wholeWidth && (wholeWidth * zoom) / 100;
  });

  /** The page to show, rendered as large as the backend renders: fit in
   * the area times the percentage, so the Whole page times it, or at the
   * area's width at Full width. */
  let wanted = $derived.by((): Shot | null => {
    if (!score || pages === null || !size) return null;
    const scale = typeof zoom === "number" ? zoom / 100 : 1;
    const width = devicePixels(size.width * scale);
    const height =
      zoom === "fullWidth" ? MAX_SIDE : devicePixels(size.height * scale);
    return {
      src: `http://score.localhost/${score.id}/${score.page}?width=${width}&height=${height}`,
      alt: `${score.title}, page ${score.page} of ${pages}`,
      page: `${score.id}/${score.page}`,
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
      const next = { width, height };
      if (size === null) {
        size = next;
        return;
      }
      // The centre of the view is kept from the start of a resize.
      const centre = settling === undefined ? holdAt(centreOf()) : anchor;
      clearTimeout(settling);
      settling = setTimeout(() => {
        settling = undefined;
        anchor = centre && { ...centre, ...centreOf() };
        size = next;
      }, SETTLE_MS);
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

  /** The Zoom a command leads to, or null if it changes nothing. */
  function target(command: ZoomCommand): Zoom | null {
    if (!score || pages === null) return null;
    // Half a percent of slack: Full width can fall on a step.
    const step =
      command.type === "setZoom"
        ? 100
        : command.type === "zoomIn"
          ? LADDER.find((step) => step > percent + 0.5)
          : [...LADDER].reverse().find((step) => step < percent - 0.5);
    if (step === undefined) return null;
    const next = step === 100 ? "wholePage" : step;
    return next === zoom ? null : next;
  }

  /** The centre of the area, in window coordinates. */
  function centreOf(): { x: number; y: number } {
    const box = area!.getBoundingClientRect();
    return { x: box.left + box.width / 2, y: box.top + box.height / 2 };
  }

  /** The share of the page under `point`, if a page is shown. */
  function holdAt(point: { x: number; y: number }): Anchor | null {
    if (!pageImage) return null;
    return anchorAt(pageImage.getBoundingClientRect(), point.x, point.y);
  }

  /** Asks for a zoom, keeping the page under `point` (by default the
   * centre of the view) in place once it comes. */
  function zoomTo(zoom: Zoom, point = area && centreOf()) {
    anchor = point ? holdAt(point) : null;
    act({ type: "setZoom", zoom });
  }

  function zoomBy(command: ZoomCommand, point?: { x: number; y: number }) {
    const next = target(command);
    if (next !== null) zoomTo(next, point);
  }

  /** Scrolls the anchor, if any, back in place once the page is laid out. */
  function keepAnchor() {
    if (!anchor || !area || !pageImage) return;
    const by = scrollToKeep(pageImage.getBoundingClientRect(), anchor);
    area.scrollLeft += by.left;
    area.scrollTop += by.top;
    anchor = null;
  }

  // Once the page has its new width, scroll its anchor back in place.
  $effect(() => {
    void pageWidth;
    untrack(keepAnchor);
  });

  /** Shows a page that arrived; a new page shows from its top. The first
   * one shows at the place the backend gives, if any: where the History
   * left it. */
  async function arrived(shot: Shot, image: HTMLImageElement) {
    const first = shown === null;
    if (shot.page !== shown?.page && area) area.scrollTop = 0;
    shown = shot;
    shownPixels = image.naturalWidth;
    if (image.naturalHeight > 0) {
      aspect = image.naturalWidth / image.naturalHeight;
    }
    const place = score?.place;
    if (first && place && area) {
      anchor = { ...centreOf(), fx: place.x, fy: place.y };
    }
    await tick();
    keepAnchor();
    refine();
  }

  /** Once the scrolling settles, renders the seen region sharp and tells
   * the backend where the view is. */
  function onscroll() {
    clearTimeout(scrolling);
    scrolling = setTimeout(() => {
      refine();
      tellPlace();
    }, SETTLE_MS);
  }

  /** Tells the backend which point of the page is at the centre of the
   * view, to come back there through the History. */
  function tellPlace() {
    const held = pageImage && holdAt(centreOf());
    if (!held) return;
    // As finely as the backend keeps it, so that an unchanged place is
    // not sent again.
    const share = (value: number) =>
      Math.round(Math.min(1, Math.max(0, value)) * 10000) / 10000;
    const place: Place = { x: share(held.fx), y: share(held.fy) };
    if (place.x === score?.place?.x && place.y === score.place.y) return;
    act({ type: "setPlace", place });
  }

  /** Asks for the part of the page in sight, rendered at the Zoom, when the
   * whole page shown has fewer pixels than the Zoom needs. */
  function refine() {
    if (!area || !pageImage || !score || !wanted || pageWidth === null) return;
    const ratio = window.devicePixelRatio;
    const needed = Math.min(MAX_PAGE_SIDE, Math.round(pageWidth * ratio));
    if (shownPixels >= needed) return;
    const view = area.getBoundingClientRect();
    const page = pageImage.getBoundingClientRect();
    const left = Math.max(view.left, page.left);
    const top = Math.max(view.top, page.top);
    const right = Math.min(view.left + view.width, page.left + page.width);
    const bottom = Math.min(view.top + view.height, page.top + page.height);
    if (right <= left || bottom <= top) return;
    // Device pixels of the page rendered `needed` wide, per CSS pixel.
    const scale = needed / page.width;
    const x = Math.floor((left - page.left) * scale);
    const y = Math.floor((top - page.top) * scale);
    const width = Math.min(
      MAX_SIDE,
      needed - x,
      Math.ceil((right - left) * scale),
    );
    const height = Math.min(
      MAX_SIDE,
      MAX_PAGE_SIDE - y,
      Math.ceil((bottom - top) * scale),
    );
    wantedSharp = {
      src: `http://score.localhost/${score.id}/${score.page}?pageWidth=${needed}&left=${x}&top=${y}&width=${width}&height=${height}`,
      of: wanted.src,
      left: page.left - view.left + area.scrollLeft + x / scale,
      top: page.top - view.top + area.scrollTop + y / scale,
      width: width / scale,
      height: height / scale,
    };
  }

  /** Holding the middle button drags the page under the cursor; the
   * WebView's own autoscroll never starts. */
  function onmousedown(event: MouseEvent) {
    if (event.button !== 1) return;
    event.preventDefault();
    const { scrollLeft: left, scrollTop: top } = area!;
    grab = { x: event.clientX, y: event.clientY, left, top };
  }

  function onmousemove(event: MouseEvent) {
    if (!grab) return;
    area!.scrollLeft = grab.left - (event.clientX - grab.x);
    area!.scrollTop = grab.top - (event.clientY - grab.y);
  }

  function onmouseup(event: MouseEvent) {
    if (event.button === 1) grab = null;
  }

  /** A shortcut acts as a click on its button: same action, and nothing
   * when the button is disabled. A zoom key never reaches the WebView. */
  function onkeydown(event: KeyboardEvent) {
    if (event.defaultPrevented) return;
    const zooming = zoomShortcut(event);
    if (zooming) {
      event.preventDefault();
      zoomBy(zooming);
      return;
    }
    if (ownsKey(event.target, event.key)) return;
    const command = pageShortcut(event);
    if (!command) return;
    event.preventDefault();
    if (enabled(command)) act(command);
  }

  /** Ctrl+wheel zooms a step each time the wheel adds up to `WHEEL_STEP`.
   * The listener is not passive, to keep the gesture from the WebView. */
  function wheelZoom(area: HTMLElement) {
    let distance = 0;
    const onwheel = (event: WheelEvent) => {
      if (!event.ctrlKey) return;
      event.preventDefault();
      distance += event.deltaY;
      if (Math.abs(distance) < WHEEL_STEP) return;
      zoomBy(
        { type: distance < 0 ? "zoomIn" : "zoomOut" },
        { x: event.clientX, y: event.clientY },
      );
      distance = 0;
    };
    area.addEventListener("wheel", onwheel, { passive: false });
    return () => area.removeEventListener("wheel", onwheel);
  }

  const BUTTONS: [PageCommand["type"], string, string][] = [
    ["firstPage", "First page", "⏮"],
    ["previousPage", "Previous page", "‹"],
    ["nextPage", "Next page", "›"],
    ["lastPage", "Last page", "⏭"],
  ];
</script>

<svelte:window {onkeydown} {onmousemove} {onmouseup} />

<section class="viewer" aria-label="Viewer">
  {#if !score}
    <h1>Viewer</h1>
    <p class="empty">Open a score from the Library.</p>
  {:else}
    <header class="bar">
      <h1>{score.title}</h1>
      {#if pages !== null}
        <div class="zoom">
          <button
            aria-pressed={zoom === "wholePage"}
            onclick={() => zoomTo("wholePage")}
          >
            Whole page
          </button>
          <button
            aria-pressed={zoom === "fullWidth"}
            onclick={() => zoomTo("fullWidth")}
          >
            Full width
          </button>
          <button
            aria-label="Zoom out"
            title="Zoom out (Ctrl+minus)"
            disabled={target({ type: "zoomOut" }) === null}
            onclick={() => zoomBy({ type: "zoomOut" })}
          >
            −
          </button>
          <span class="level">
            {Math.round(percent)} %
          </span>
          <button
            aria-label="Zoom in"
            title="Zoom in (Ctrl+plus)"
            disabled={target({ type: "zoomIn" }) === null}
            onclick={() => zoomBy({ type: "zoomIn" })}
          >
            +
          </button>
        </div>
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
      <!-- Focusable, so that the keyboard can scroll a zoomed page; the
           middle button drag is a mouse shortcut for the same scrolling. -->
      <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
      <div
        class="area"
        role="region"
        aria-label="Page"
        tabindex="0"
        class:panning={grab !== null}
        class:fit={pageWidth === null}
        bind:this={area}
        {onmousedown}
        {onscroll}
        {@attach measure}
        {@attach wheelZoom}
      >
        {#if shown}
          <img
            bind:this={pageImage}
            class="page"
            class:wide={pageWidth !== null}
            style:width={pageWidth === null ? null : `${pageWidth}px`}
            src={shown.src}
            alt={shown.alt}
          />
        {/if}
        {#if sharp && sharp.of === wanted?.src && shown?.src === wanted.src}
          <img
            class="region"
            style:left="{sharp.left}px"
            style:top="{sharp.top}px"
            style:width="{sharp.width}px"
            style:height="{sharp.height}px"
            src={sharp.src}
            alt=""
          />
        {/if}
        {#if wantedSharp && wantedSharp.src !== sharp?.src}
          <!-- Fetched out of sight; a failure keeps the page as it is. -->
          <img
            hidden
            src={wantedSharp.src}
            alt=""
            onload={() => (sharp = wantedSharp)}
            onerror={() => (wantedSharp = null)}
          />
        {/if}
        {#if wanted && wanted.src !== shown?.src}
          <!-- Fetched out of sight: the page shown stays until it arrives. -->
          <img
            hidden
            src={wanted.src}
            alt=""
            onload={(event) =>
              wanted &&
              arrived(wanted, event.currentTarget as HTMLImageElement)}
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

  .zoom,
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

  .level {
    min-width: 6em;
    text-align: center;
    font-variant-numeric: tabular-nums;
  }

  .position {
    margin: 0 8px;
    min-width: 4.5em;
    text-align: center;
    font-variant-numeric: tabular-nums;
  }

  /* Auto margins centre a page smaller than the area, and never push a
     larger one out of reach of the scrollbars, unlike centring. The gutter
     stays, so that a scrollbar coming and going does not change the width
     and render again. */
  .area {
    position: relative;
    flex: 1;
    min-height: 0;
    display: grid;
    overflow: auto;
    scrollbar-gutter: stable;
  }

  /* At Whole page, the one cell is exactly the area, so that the page's
     max-width and max-height are the area's: an auto track would grow to
     the image's own size and overflow. Nothing scrolls then, but the
     gutter stays: the width must not change between Zooms, or the page
     would be laid out on the old width until the new one settles. */
  .area.fit {
    grid-template: minmax(0, 1fr) / minmax(0, 1fr);
    overflow: hidden;
  }

  .area.panning {
    cursor: grabbing;
  }

  .page {
    margin: auto;
    max-width: 100%;
    max-height: 100%;
    background: #fff;
    box-shadow: var(--shadow);
  }

  .region {
    position: absolute;
    pointer-events: none;
  }

  .page.wide {
    max-width: none;
    max-height: none;
    height: auto;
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
