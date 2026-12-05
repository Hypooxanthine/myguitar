<!-- The viewer: the Open score, one page or Spread at a time, at its
     Zoom. -->
<script lang="ts">
  import { onDestroy, tick, untrack } from "svelte";
  import { SvelteMap } from "svelte/reactivity";
  import { type Anchor, anchorAt, scrollToKeep } from "./anchor";
  import type { Action, PagesShown, Place, ViewerView, Zoom } from "./backend";
  import {
    type Box,
    type Layout,
    type Scene,
    type Sheet,
    layOut,
    overlap,
    pagesOf,
    percentOf,
  } from "./layout";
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

  /** A page to render: where to get it and what it shows. */
  type Shot = { page: number; src: string; alt: string };

  /** The area's size in CSS pixels, once known and settled. */
  let size = $state<{ width: number; height: number } | null>(null);
  /** The Score and the page of the sheet shown, once its pages arrived. */
  let shown = $state<{ id: number; first: number } | null>(null);
  /** The address of each page that arrived, by `id/page`. */
  const arrivedSrc = new SvelteMap<string, string>();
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
  type Sharp = Box & { src: string; of: string };
  /** The sharp region shown over each page, by page, and those coming. */
  const sharp = new SvelteMap<number, Sharp>();
  const wantedSharp = new SvelteMap<number, Sharp>();

  let area = $state<HTMLElement>();
  /** The point of a sheet to keep in place once its size changes. */
  let anchor: (Anchor & { first: number }) | null = null;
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
  let sizes = $derived(score?.sizes ?? []);

  let zoom = $derived<Zoom>(score?.zoom ?? "wholePage");
  let pagesShown = $derived<PagesShown>(
    score?.pagesShown ?? { count: "one", left: "odd" },
  );
  /** The pages shown with the page of the Open score. */
  let sheetPages = $derived(
    score && pages !== null ? pagesOf(score.page, pages, pagesShown) : [],
  );

  /** What the layout needs, once the area's size is known. */
  let scene = $derived.by((): Scene | null => {
    if (!score || pages === null || !size) return null;
    return { sizes, shown: pagesShown, zoom, area: size };
  });

  /** The Zoom in percent of Whole page; Full width counts as 100 until the
   * area's size is known. */
  let percent = $derived.by((): number => {
    if (typeof zoom === "number") return zoom;
    return scene ? percentOf(scene, score!.page) : 100;
  });

  /** The sheet the backend shows, laid out. */
  let wantedLayout = $derived.by((): Layout | null => {
    return scene && layOut(scene, score!.page);
  });

  /** The sheet shown, laid out, until the wanted one arrives. */
  let shownLayout = $derived.by((): Layout | null => {
    if (!scene || !shown || shown.id !== score!.id) return null;
    if (shown.first > sizes.length) return null;
    return layOut(scene, shown.first);
  });

  /** The pages to render, as large as the backend renders them. */
  let wanted = $derived.by((): Shot[] => {
    if (!score || !wantedLayout) return [];
    return wantedLayout.sheets.flatMap((sheet) =>
      sheet.pages.map(({ page, box }) => ({
        page,
        src: srcOf(page, box),
        alt: `${score.title}, page ${page} of ${pages}`,
      })),
    );
  });

  /** The size in device pixels to render a page filling `box` at, within
   * what the backend renders. */
  function pixelsOf(box: Box): { width: number; height: number } {
    const ratio = window.devicePixelRatio;
    const over = Math.max(
      1,
      (Math.max(box.width, box.height) * ratio) / MAX_SIDE,
    );
    const pixels = (css: number) =>
      Math.min(MAX_SIDE, Math.max(1, Math.round((css * ratio) / over)));
    return { width: pixels(box.width), height: pixels(box.height) };
  }

  /** The address of a page rendered to fill `box`. */
  function srcOf(page: number, box: Box): string {
    const { width, height } = pixelsOf(box);
    return `http://score.localhost/${score!.id}/${page}?width=${width}&height=${height}`;
  }

  /** Names a page of the Open score. */
  function keyOf(page: number): string {
    return `${score!.id}/${page}`;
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
      // The centre of the view is kept from the start of a resize: the
      // content is still laid out for the size before.
      const centre = settling === undefined ? holdAt(centreOf()) : anchor;
      clearTimeout(settling);
      settling = setTimeout(() => {
        settling = undefined;
        size = next;
        anchor = centre && { ...centre, ...centreOf() };
      }, SETTLE_MS);
    });
    observer.observe(area);
    return () => observer.disconnect();
  }

  function enabled(command: PageCommand): boolean {
    if (!score || pages === null) return false;
    const back =
      command.type === "firstPage" || command.type === "previousPage";
    return back ? score.page > 1 : sheetPages[sheetPages.length - 1] < pages;
  }

  /** Shows One page or Two pages, or puts other pages on the left. */
  function showPages(next: PagesShown) {
    act({ type: "setPagesShown", pagesShown: next });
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

  /** The centre of the area at the size the content is laid out for,
   * from its top left corner. */
  function centreOf(): { x: number; y: number } {
    return { x: (size?.width ?? 0) / 2, y: (size?.height ?? 0) / 2 };
  }

  /** A point of the window, from the area's top left corner. */
  function inArea(event: MouseEvent): { x: number; y: number } {
    const box = area!.getBoundingClientRect();
    return { x: event.clientX - box.left, y: event.clientY - box.top };
  }

  /** Where `box` of the content is seen, from the area's top left
   * corner. */
  function seen(box: Box): Box {
    return {
      ...box,
      left: box.left - area!.scrollLeft,
      top: box.top - area!.scrollTop,
    };
  }

  /** The sheet shown, if any. */
  function shownSheet(): Sheet | null {
    return shownLayout?.sheets[0] ?? null;
  }

  /** The share of the sheet shown under `point` of the area, if a sheet is
   * shown. */
  function holdAt(point: { x: number; y: number }) {
    const sheet = shownSheet();
    if (!sheet || !area) return null;
    return {
      ...anchorAt(seen(sheet.box), point.x, point.y),
      first: sheet.first,
    };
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

  /** Scrolls the anchor, if any, back in place once the sheet is laid
   * out. */
  function keepAnchor() {
    const sheet = shownSheet();
    if (!anchor || !area || !sheet || sheet.first !== anchor.first) return;
    const by = scrollToKeep(seen(sheet.box), anchor);
    area.scrollLeft += by.left;
    area.scrollTop += by.top;
    anchor = null;
  }

  // Once the sheet has its new size, scroll its anchor back in place.
  $effect(() => {
    void shownLayout;
    untrack(keepAnchor);
  });

  /** Keeps a page that arrived, and shows the wanted sheet once all its
   * pages are there. */
  function arrived(shot: Shot) {
    arrivedSrc.set(keyOf(shot.page), shot.src);
    const all = wanted.every(
      ({ page, src }) => arrivedSrc.get(keyOf(page)) === src,
    );
    if (!all || !score || !wantedLayout) return;
    const first = wantedLayout.sheets[0].first;
    if (shown?.id === score.id && shown.first === first) {
      void refineLater();
      return;
    }
    show(first);
  }

  /** Shows the sheet of `first`, from its top; the first sheet shown comes
   * at the place the backend gives, if any: where the History left it. */
  function show(first: number) {
    const opening = shown === null;
    const kept = new Set(wanted.map(({ page }) => keyOf(page)));
    for (const key of arrivedSrc.keys()) {
      if (!kept.has(key)) arrivedSrc.delete(key);
    }
    sharp.clear();
    wantedSharp.clear();
    shown = { id: score!.id, first };
    turnedFrom = null;
    if (area) area.scrollTop = 0;
    const place = score!.place;
    if (opening && place && area) {
      anchor = { ...centreOf(), fx: place.x, fy: place.y, first };
    }
    void refineLater(fromBottom);
    fromBottom = false;
  }

  /** Once the sheet is laid out, keeps its anchor, or shows its bottom,
   * and refines it. */
  async function refineLater(bottom = false) {
    await tick();
    if (bottom && area && shownLayout && size) {
      area.scrollTop = shownLayout.content.height - size.height;
    }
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

  /** Tells the backend which point of the sheet is at the centre of the
   * view, to come back there through the History. */
  function tellPlace() {
    const held = holdAt(centreOf());
    if (!held) return;
    // As finely as the backend keeps it, so that an unchanged place is
    // not sent again.
    const share = (value: number) =>
      Math.round(Math.min(1, Math.max(0, value)) * 10000) / 10000;
    const place: Place = { x: share(held.fx), y: share(held.fy) };
    const same = held.first === score?.page;
    if (same && place.x === score?.place?.x && place.y === score.place.y) {
      return;
    }
    act({ type: "setPlace", page: held.first, place });
  }

  /** Asks for the part of each page in sight, rendered at the Zoom, when
   * the whole page is rendered with fewer pixels than the Zoom needs. */
  function refine() {
    const sheet = shownSheet();
    if (!area || !sheet || !size) return;
    const ratio = window.devicePixelRatio;
    const view = {
      left: area.scrollLeft,
      top: area.scrollTop,
      width: size.width,
      height: size.height,
    };
    for (const { page, box } of sheet.pages) {
      const rendered = pixelsOf(box).width;
      const needed = Math.min(MAX_PAGE_SIDE, Math.round(box.width * ratio));
      const part = overlap(box, view);
      if (rendered >= needed || !part) continue;
      // Device pixels of the page rendered `needed` wide, per CSS pixel.
      const scale = needed / box.width;
      const x = Math.floor((part.left - box.left) * scale);
      const y = Math.floor((part.top - box.top) * scale);
      const width = Math.min(
        MAX_SIDE,
        needed - x,
        Math.ceil(part.width * scale),
      );
      const height = Math.min(
        MAX_SIDE,
        MAX_PAGE_SIDE - y,
        Math.ceil(part.height * scale),
      );
      wantedSharp.set(page, {
        of: srcOf(page, box),
        src: `http://score.localhost/${score!.id}/${page}?pageWidth=${needed}&left=${x}&top=${y}&width=${width}&height=${height}`,
        left: box.left + x / scale,
        top: box.top + y / scale,
        width: width / scale,
        height: height / scale,
      });
    }
  }

  /** The sharp region to show over `page`, if it refines what is shown. */
  function sharpOver(page: number): Sharp | null {
    const region = sharp.get(page);
    const src = wanted.find((shot) => shot.page === page)?.src;
    if (!region || region.of !== src) return null;
    return arrivedSrc.get(keyOf(page)) === src ? region : null;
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
   * Page by page, the wheel turns the page once it adds up to a step past
   * the edge. The listener is not passive, to keep these gestures from the
   * WebView. */
  function wheel(area: HTMLElement) {
    let zooming = 0;
    let pushing = 0;
    const onwheel = (event: WheelEvent) => {
      if (event.ctrlKey) {
        event.preventDefault();
        zooming += event.deltaY;
        if (Math.abs(zooming) < WHEEL_STEP) return;
        zoomBy({ type: zooming < 0 ? "zoomIn" : "zoomOut" }, inArea(event));
        zooming = 0;
        return;
      }
      const forward = event.deltaY > 0;
      if (event.shiftKey || event.deltaY === 0 || !atEdge(forward)) {
        pushing = 0;
        return;
      }
      event.preventDefault();
      // A push the other way starts again.
      if (pushing !== 0 && pushing > 0 !== forward) pushing = 0;
      pushing += event.deltaY;
      if (Math.abs(pushing) < WHEEL_STEP) return;
      pushing = 0;
      turnByWheel(forward);
    };
    area.addEventListener("wheel", onwheel, { passive: false });
    return () => area.removeEventListener("wheel", onwheel);
  }

  /** Whether the sheet shown is seen to its bottom (`forward`) or its
   * top, Page by page. */
  function atEdge(forward: boolean): boolean {
    if (score?.scrolling !== "pageByPage" || !shownLayout || !size) {
      return false;
    }
    const top = area!.scrollTop;
    // A pixel of slack: scrolling stops on fractions.
    if (!forward) return top <= 1;
    return top + size.height >= shownLayout.content.height - 1;
  }

  /** The page the wheel last turned from, until the new one is shown: one
   * turn at a time. */
  let turnedFrom: number | null = null;
  /** Whether the page coming shows from its bottom. */
  let fromBottom = false;

  function turnByWheel(forward: boolean) {
    const type = forward ? "nextPage" : "previousPage";
    if (!score || !enabled({ type }) || turnedFrom === score.page) return;
    if (shown?.first !== score.page) return;
    turnedFrom = score.page;
    fromBottom = !forward;
    act({ type });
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
        <div class="pages">
          <button
            aria-pressed={pagesShown.count === "two"}
            onclick={() =>
              showPages({
                ...pagesShown,
                count: pagesShown.count === "two" ? "one" : "two",
              })}
          >
            Two pages
          </button>
          {#if pagesShown.count === "two"}
            <button
              aria-pressed={pagesShown.left === "odd"}
              onclick={() => showPages({ ...pagesShown, left: "odd" })}
            >
              Odd on left
            </button>
            <button
              aria-pressed={pagesShown.left === "even"}
              onclick={() => showPages({ ...pagesShown, left: "even" })}
            >
              Even on left
            </button>
          {/if}
        </div>
        <div class="turns">
          {#each BUTTONS as [type, label, glyph] (type)}
            {#if type === "nextPage"}
              {@const span = sheetPages.join("–")}
              <p class="position" role="status">
                <span class="visually-hidden">
                  {sheetPages.length > 1 ? "Pages" : "Page"}
                  {span} of {pages}
                </span>
                <span aria-hidden="true">{span} / {pages}</span>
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
        class:fit={zoom === "wholePage"}
        bind:this={area}
        {onmousedown}
        {onscroll}
        {@attach measure}
        {@attach wheel}
      >
        {#if shownLayout}
          <div
            class="content"
            style:width="{shownLayout.content.width}px"
            style:height="{shownLayout.content.height}px"
          >
            {#each shownLayout.sheets as sheet (sheet.first)}
              {#each sheet.pages as { page, box } (page)}
                {@const src = arrivedSrc.get(keyOf(page))}
                {@const region = sharpOver(page)}
                {#if src}
                  <img
                    class="page"
                    style:left="{box.left}px"
                    style:top="{box.top}px"
                    style:width="{box.width}px"
                    style:height="{box.height}px"
                    {src}
                    alt="{score.title}, page {page} of {pages}"
                  />
                {/if}
                {#if region}
                  <img
                    class="region"
                    style:left="{region.left}px"
                    style:top="{region.top}px"
                    style:width="{region.width}px"
                    style:height="{region.height}px"
                    src={region.src}
                    alt=""
                  />
                {/if}
              {/each}
            {/each}
          </div>
        {/if}
        {#each wantedSharp as [page, region] (page)}
          {#if region.src !== sharp.get(page)?.src}
            <!-- Fetched out of sight; a failure keeps the page as it is. -->
            <img
              hidden
              src={region.src}
              alt=""
              onload={() => sharp.set(page, region)}
              onerror={() => wantedSharp.delete(page)}
            />
          {/if}
        {/each}
        {#each wanted as shot (shot.src)}
          {#if arrivedSrc.get(keyOf(shot.page)) !== shot.src}
            <!-- Fetched out of sight: the page shown stays until it arrives. -->
            <img
              hidden
              src={shot.src}
              alt=""
              onload={() => arrived(shot)}
              onerror={() => (failed = shot.src)}
            />
          {/if}
        {/each}
        {#if wanted.some((shot) => shot.src === failed)}
          <p class="error failure" role="alert">This page cannot be shown.</p>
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

  /* The controls wrap below the title in a narrow window. */
  .bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 16px;
  }

  .bar h1 {
    flex: 1 1 12em;
  }

  .zoom,
  .pages,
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
    min-width: 6em;
    text-align: center;
    font-variant-numeric: tabular-nums;
  }

  /* The content is laid out from the pages' sizes, at least as large as
     the area. The gutter stays, so that a scrollbar coming and going does
     not change the width and render again. */
  .area {
    position: relative;
    flex: 1;
    min-height: 0;
    overflow: auto;
    scrollbar-gutter: stable;
  }

  /* At Whole page nothing scrolls, but the gutter stays: the width must
     not change between Zooms, or the page would be laid out on the old
     width until the new one settles. */
  .area.fit {
    overflow: hidden;
  }

  .area.panning {
    cursor: grabbing;
  }

  .content {
    position: relative;
  }

  .page {
    position: absolute;
    background: #fff;
    box-shadow: var(--shadow);
  }

  .region {
    position: absolute;
    pointer-events: none;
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
