<!-- The viewer: the Open score at its Zoom, one page or Spread at a time,
     or every page in a column or a row. -->
<script lang="ts">
  import { onDestroy, tick, untrack } from "svelte";
  import { SvelteMap } from "svelte/reactivity";
  import { type Anchor, anchorAt, scrollToKeep } from "./anchor";
  import PageAnnotations from "./PageAnnotations.svelte";
  import { type Direction, end, glide as glideFor } from "./autoscroll";
  import type {
    Action,
    AnnotationView,
    Color,
    Link,
    Place,
    Scrolling,
    Thickness,
    ViewerView,
    Zoom,
  } from "./backend";
  import {
    MAX_PAGES_PER_SPREAD,
    MAX_SPREAD_TIME,
    MIN_SPREAD_TIME,
  } from "./backend";
  import {
    type Box,
    type Layout,
    type Scene,
    type Sheet,
    type Spreads,
    layOut,
    overlap,
    pagesOf,
    percentOf,
    sheetAt,
    zoomOf,
  } from "./layout";
  import {
    type AnnotationKind,
    type PageCommand,
    type ZoomCommand,
    autoscrollShortcut,
    editShortcut,
    kindShortcut,
    ownsKey,
    pageShortcut,
    zoomShortcut,
  } from "./shortcuts";
  import { chosen } from "./annotation-kind";
  import { COLORS, THICKNESSES, paint, widthOf } from "./stroke";
  import { FILLED, ICONS, type IconName } from "./icons";

  /** How long the area keeps a new size before its page is asked again. */
  const SETTLE_MS = 150;
  /** How often the Autoscroll renders the seen region sharp and tells
   * the backend where the view is, as scrolling never settles. */
  const AUTOSCROLL_SETTLE_MS = 500;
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

  let {
    view,
    act,
    walks = 0,
  }: {
    view: ViewerView;
    act: (action: Action) => void;
    /** How many steps of the History were walked: each stops the
     * Autoscroll. */
    walks?: number;
  } = $props();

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
  /** Whether the area's size changed a moment ago, and may still. */
  let resizing = $state(false);
  /** Waits for the scrolling to settle before rendering the seen region. */
  let settlingScroll: ReturnType<typeof setTimeout> | undefined;
  onDestroy(() => {
    clearTimeout(settling);
    clearTimeout(settlingScroll);
  });
  /** How far the area is scrolled, followed as it scrolls. */
  let scrolled = $state({ left: 0, top: 0 });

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
  /** The Links of the Open score, by the page they sit on. */
  let links = $derived.by(() => {
    const byPage = new Map<number, Link[]>();
    for (const link of score?.links ?? []) {
      byPage.set(link.page, [...(byPage.get(link.page) ?? []), link]);
    }
    return byPage;
  });
  /** The Annotations of the Open score, by the page they sit on. */
  let annotations = $derived.by(() => {
    const byPage = new Map<number, AnnotationView[]>();
    for (const annotation of score?.annotations ?? []) {
      const page = annotation.page;
      byPage.set(page, [...(byPage.get(page) ?? []), annotation]);
    }
    return byPage;
  });
  /** Whether a click on a page places an Annotation there. Never saved,
   * and never together with the Autoscroll. */
  let annotating = $state(false);

  /** What Annotating places on a page, kept while myguitar runs. */
  let kind = $state<AnnotationKind>(chosen.kind);

  function choose(picked: AnnotationKind) {
    kind = picked;
    chosen.kind = picked;
  }

  /** What the Pen draws in, kept while myguitar runs. */
  let color = $state<Color>(chosen.color);
  let thickness = $state<Thickness>(chosen.thickness);

  function chooseColor(picked: Color) {
    color = picked;
    chosen.color = picked;
  }

  function chooseThickness(picked: Thickness) {
    thickness = picked;
    chosen.thickness = picked;
  }

  const KINDS: [AnnotationKind & IconName, string, string][] = [
    ["text", "Text", "Text (T): click a page to write on it"],
    ["pen", "Pen", "Pen (P): draw on the pages"],
    ["eraser", "Eraser", "Eraser (E): remove what it passes over"],
  ];

  /** Whether the Open score's Annotations are hidden. */
  let hidden = $derived(score?.annotationsHidden ?? false);

  /** Starts or ends Annotating; starting stops the Autoscroll and shows
   * the Annotations. */
  function toggleAnnotating() {
    annotating = !annotating;
    if (!annotating) return;
    autoscrolling = false;
    if (hidden) act({ type: "setAnnotationsHidden", hidden: false });
  }

  /** Hides or shows the Annotations; hiding ends Annotating. */
  function toggleHidden() {
    if (!hidden) annotating = false;
    act({ type: "setAnnotationsHidden", hidden: !hidden });
  }

  /** Null without a readable open score. */
  let pages = $derived(score?.pages ?? null);
  let sizes = $derived(score?.sizes ?? []);

  let zoom = $derived<Zoom>(score?.zoom ?? "wholePage");
  let spreads = $derived<Spreads>({
    per: score?.pagesPerSpread ?? 1,
    music: score?.firstPageOfMusic ?? 1,
  });
  let scrolling = $derived<Scrolling>(score?.scrolling ?? "pageByPage");
  /** Whether every page is laid out, in a column or a row. */
  let continuous = $derived(scrolling !== "pageByPage");
  /** Why the Autoscroll cannot run, if so: its tooltip. */
  let noAutoscroll = $derived(
    continuous ? undefined : "Autoscroll needs continuous scrolling",
  );

  /** Sends a Spread time typed in whole seconds within the bounds; any
   * other entry gives back the one kept. */
  function setSpreadTime(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    const seconds = Number(input.value);
    const valid =
      input.value !== "" &&
      Number.isInteger(seconds) &&
      seconds >= MIN_SPREAD_TIME &&
      seconds <= MAX_SPREAD_TIME;
    if (valid) {
      act({ type: "setSpreadTime", spreadTime: seconds });
    } else {
      input.value = String(score!.spreadTime);
    }
  }

  /** Whether the Autoscroll runs. Never saved: a Score opens without. */
  let autoscrolling = $state(false);
  /** Until when the Autoscroll lets the user scroll, in the time of
   * `performance.now()`. */
  let handUntil = 0;

  /** Lets the user scroll, the Autoscroll following on once it settles. */
  function byHand() {
    handUntil = performance.now() + SETTLE_MS;
  }

  /** Where the area is scrolled along the Scrolling. */
  function offset(): number {
    return scrolling === "horizontal" ? area!.scrollLeft : area!.scrollTop;
  }

  function scrollAlong(position: number) {
    if (scrolling === "horizontal") area!.scrollLeft = position;
    else area!.scrollTop = position;
  }

  /** The farthest the area scrolls along the Scrolling. */
  function farthest(): number {
    return end(layout!, direction, size!);
  }

  let direction = $derived<Direction>(
    scrolling === "horizontal" ? "horizontal" : "vertical",
  );

  /** Starts or stops the Autoscroll; at the end, it does not start. */
  function toggleAutoscroll() {
    if (autoscrolling) {
      autoscrolling = false;
      return;
    }
    if (!continuous || !area || !layout || !size) return;
    // A pixel of slack: scrolling stops on fractions.
    if (offset() >= farthest() - 1) return;
    autoscrolling = true;
    annotating = false;
  }

  // Another Score, Page by page or a step of the History stop it.
  let stops = $derived(`${score?.id}/${continuous}/${walks}`);
  $effect(() => {
    void stops;
    autoscrolling = false;
  });

  // Another Score or a step of the History end Annotating.
  let ends = $derived(`${score?.id}/${walks}`);
  $effect(() => {
    void ends;
    annotating = false;
  });

  // Each frame, moves on by the time elapsed: a frame late, as when the
  // WebView slows a hidden window, catches up. The position is kept with
  // its fractions, which the area rounds away at slow speeds.
  $effect(() => {
    if (!autoscrolling) return;
    let previous = performance.now();
    let position = untrack(offset);
    let written = position;
    let frame = requestAnimationFrame(step);
    // Scrolling never settles meanwhile: what it does then is done every
    // so often.
    const settling = setInterval(() => {
      if (!area) return;
      scrolled = { left: area.scrollLeft, top: area.scrollTop };
      forget();
      refine();
      tellPlace();
    }, AUTOSCROLL_SETTLE_MS);
    function step(now: number) {
      const seconds = Math.max(0, now - previous) / 1000;
      previous = now;
      if (!area || !layout || !size || !score) {
        autoscrolling = false;
        return;
      }
      const at = offset();
      // Moved otherwise: by hand, a turn or a Link.
      if (Math.abs(at - written) >= 1) byHand();
      if (now < handUntil || anchor || grab) {
        position = written = at;
      } else {
        position = glideFor(
          layout,
          direction,
          size,
          position,
          seconds,
          score.spreadTime,
        );
        scrollAlong(position);
        written = offset();
        if (position >= farthest()) {
          autoscrolling = false;
          return;
        }
      }
      frame = requestAnimationFrame(step);
    }
    return () => {
      cancelAnimationFrame(frame);
      clearInterval(settling);
    };
  });

  /** The Zoom the pages show at: Full width shows at Whole page
   * Horizontal. */
  let shownZoom = $derived(zoomOf({ zoom, scrolling }));
  /** The pages shown with the page of the Open score. */
  let sheetPages = $derived(
    score && pages !== null ? pagesOf(score.page, pages, spreads) : [],
  );

  /** What the layout needs, once the area's size is known. */
  let scene = $derived.by((): Scene | null => {
    if (!score || pages === null || !size) return null;
    return { sizes, spreads, zoom, scrolling, area: size };
  });

  /** The Zoom in percent of Whole page; Full width counts as 100 until the
   * area's size is known. */
  let percent = $derived.by((): number => {
    if (typeof zoom === "number") return zoom;
    return scene ? percentOf(scene, score!.page) : 100;
  });

  /** The sheet the backend shows, laid out; continuously, every sheet. */
  let wantedLayout = $derived.by((): Layout | null => {
    return scene && layOut(scene, score!.page);
  });

  /** What is laid out in the area: Page by page, the sheet shown until
   * the wanted one arrives; continuously, every sheet. */
  let layout = $derived.by((): Layout | null => {
    if (continuous) return wantedLayout;
    if (!scene || !shown || shown.id !== score!.id) return null;
    if (shown.first > sizes.length) return null;
    return layOut(scene, shown.first);
  });

  /** The sheets to render: continuously, those in sight and a view's
   * length beyond, either way. */
  let near = $derived.by((): Sheet[] => {
    if (!layout || !size) return [];
    if (!continuous) return layout.sheets;
    const { width, height } = size;
    const reach = {
      left: scrolled.left - (scrolling === "horizontal" ? width : 0),
      top: scrolled.top - (scrolling === "vertical" ? height : 0),
      width: width * (scrolling === "horizontal" ? 3 : 1),
      height: height * (scrolling === "vertical" ? 3 : 1),
    };
    return layout.sheets.filter((sheet) => overlap(sheet.box, reach));
  });

  /** The pages to render, as large as the backend renders them. */
  let wanted = $derived.by((): Shot[] => {
    if (!score) return [];
    const sheets = continuous ? near : (wantedLayout?.sheets ?? []);
    return sheets.flatMap((sheet) =>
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

  /** Follows the size of the page area. Every step of a resize lays the
   * pages out at once, those shown stretched to their new size, so that
   * the tools shown or hidden and full screen move them in one go; the
   * pages are asked again once the size settles, so as not to render every
   * step of a window being resized. */
  function measure(area: HTMLElement) {
    const observer = new ResizeObserver(([entry]) => {
      const { width, height } = entry.contentRect;
      if (width <= 0 || height <= 0) return;
      const next = { width, height };
      if (size === null) {
        size = next;
        return;
      }
      // The content is still laid out for the size before.
      const centre = holdAt(centreOf());
      size = next;
      anchor = centre && { ...centre, ...centreOf() };
      resizing = true;
      clearTimeout(settling);
      settling = setTimeout(() => (resizing = false), SETTLE_MS);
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

  /** Shows `per` pages side by side. */
  function showPages(per: number) {
    act({ type: "setPagesPerSpread", pagesPerSpread: per });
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

  /** The sheet under `point` of the area, or the nearest, if any is laid
   * out. */
  function sheetUnder(point: { x: number; y: number }): Sheet | null {
    if (!layout || !area) return null;
    const x = area.scrollLeft + point.x;
    const y = area.scrollTop + point.y;
    return sheetAt(layout, x, y, scrolling !== "horizontal");
  }

  /** The share of the sheet under `point` of the area, if a sheet is
   * laid out. */
  function holdAt(point: { x: number; y: number }) {
    const sheet = sheetUnder(point);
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
    const first = anchor?.first;
    const sheet = layout?.sheets.find((sheet) => sheet.first === first);
    if (!anchor || !area || !sheet) return;
    const by = scrollToKeep(seen(sheet.box), anchor);
    area.scrollLeft += by.left;
    area.scrollTop += by.top;
    anchor = null;
  }

  // Once the sheet has its new size, scroll its anchor back in place.
  $effect(() => {
    void layout;
    untrack(keepAnchor);
  });

  /** Names a page and a place of it, to compare them. */
  function spotOf(page: number, place: Place | null): string {
    return place ? `${page}/${place.x}/${place.y}` : `${page}`;
  }

  /** The page and place the backend last gave, and the last the Viewer
   * told it or showed: a place the backend gives that is neither is a
   * move of its own, such as a Link or a step of the History. */
  let given: string | null = null;
  let told: string | null = null;

  /** Whether the backend moves the view to `place` of `page`. */
  function moving(page: number, place: Place | null): boolean {
    const spot = spotOf(page, place);
    const moves = place !== null && spot !== given && spot !== told;
    given = spot;
    return moves;
  }

  /** Shows `place` of the sheet of `first` at the centre of the view. */
  function showPlace(first: number, place: Place) {
    anchor = { ...centreOf(), fx: place.x, fy: place.y, first };
    told = spotOf(first, place);
  }

  // Page by page, shows a new place the backend gives on the sheet shown;
  // another sheet comes at its place once it arrives.
  $effect(() => {
    if (continuous || !score) return;
    const { page, place } = score;
    untrack(() => {
      const moves = moving(page, place);
      if (!moves || !place || shown?.id !== score.id) return;
      if (shown.first !== page) return;
      showPlace(page, place);
      keepAnchor();
    });
  });

  /** What the content was last laid out for continuously, to show the
   * page and place the backend gives when it changes. */
  let followed: string | null = null;
  /** Where the Viewer itself last scrolled to continuously: the backend
   * already knows that place. */
  let moved: { left: number; top: number } | null = null;

  // Continuously, shows the page the backend gives when it is not the one
  // at the centre: a turn, a step of the History, or another layout.
  $effect(() => {
    if (!continuous || !layout || !score) {
      followed = null;
      return;
    }
    const key = `${score.id}/${scrolling}/${spreads.per}/${spreads.music}`;
    const { page, place } = score;
    untrack(() => follow(key, page, place));
  });

  function follow(key: string, page: number, place: Place | null) {
    // Page by page starts afresh after continuous scrolling.
    shown = null;
    const spot = spotOf(page, place);
    // The page and place given or told already: the view may have scrolled
    // on since, by hand or by the Autoscroll, and stays where it is.
    const known = spot === given || spot === told;
    const moves = moving(page, place);
    if (anchor || !area) return;
    const fresh = key !== followed;
    followed = key;
    if (!fresh && known) return;
    if (!fresh && !moves && sheetUnder(centreOf())?.first === page) return;
    const sheet = layout!.sheets.find((sheet) => sheet.first === page);
    if (!sheet) return;
    if (place) {
      showPlace(page, place);
      keepAnchor();
    } else if (scrolling === "vertical") {
      area.scrollTop = sheet.box.top;
    } else {
      area.scrollLeft = sheet.box.left;
    }
    moved = { left: area.scrollLeft, top: area.scrollTop };
  }

  /** Keeps a page that arrived, and refines the sheet shown once all its
   * pages are there. */
  function arrived(shot: Shot) {
    arrivedSrc.set(keyOf(shot.page), shot.src);
    if (continuous) {
      refine();
      return;
    }
    // A new sheet is shown by the effect below; the one shown is refined.
    const first = wantedLayout?.sheets[0].first;
    if (allArrived() && shown?.id === score?.id && shown?.first === first) {
      void refineLater();
    }
  }

  /** Whether every page wanted is there, at the size wanted. */
  function allArrived(): boolean {
    return wanted.every(({ page, src }) => arrivedSrc.get(keyOf(page)) === src);
  }

  // Page by page, shows the wanted sheet once all its pages are there:
  // they may be there already, rendered at the same size continuously.
  $effect(() => {
    if (continuous || !score || !wantedLayout || !allArrived()) return;
    const first = wantedLayout.sheets[0].first;
    if (shown?.id === score.id && shown.first === first) return;
    untrack(() => show(first));
  });

  /** Shows the sheet of `first`, from its top, or at the place the backend
   * gives, if any: where the History left it, or where a Link leads. */
  function show(first: number) {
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
    if (place && area) showPlace(first, place);
    void refineLater(fromBottom);
    fromBottom = false;
  }

  /** Once the sheet is laid out, keeps its anchor, or shows its bottom,
   * and refines it. */
  async function refineLater(bottom = false) {
    await tick();
    if (bottom && area && layout && size) {
      area.scrollTop = layout.content.height - size.height;
    }
    keepAnchor();
    refine();
  }

  /** Once the scrolling settles, renders the seen region sharp and tells
   * the backend where the view is. */
  function onscroll() {
    scrolled = { left: area!.scrollLeft, top: area!.scrollTop };
    clearTimeout(settlingScroll);
    settlingScroll = setTimeout(() => {
      glide = null;
      forget();
      refine();
      tellPlace();
    }, SETTLE_MS);
  }

  /** Drops the pages and regions out of reach, continuously. */
  function forget() {
    if (!continuous) return;
    const kept = new Set(wanted.map(({ page }) => page));
    for (const key of arrivedSrc.keys()) {
      if (!kept.has(Number(key.split("/")[1]))) arrivedSrc.delete(key);
    }
    for (const page of [...sharp.keys(), ...wantedSharp.keys()]) {
      if (!kept.has(page)) {
        sharp.delete(page);
        wantedSharp.delete(page);
      }
    }
  }

  /** Tells the backend which point of the sheet is at the centre of the
   * view, to come back there through the History. */
  function tellPlace() {
    const still =
      moved?.left === area?.scrollLeft && moved?.top === area?.scrollTop;
    const held = holdAt(centreOf());
    if (!held || (continuous && still)) return;
    // As finely as the backend keeps it, so that an unchanged place is
    // not sent again.
    const share = (value: number) =>
      Math.round(Math.min(1, Math.max(0, value)) * 10000) / 10000;
    const place: Place = { x: share(held.fx), y: share(held.fy) };
    const same = held.first === score?.page;
    if (same && place.x === score?.place?.x && place.y === score.place.y) {
      return;
    }
    told = spotOf(held.first, place);
    act({ type: "setPlace", page: held.first, place });
  }

  /** Follows `link`: its destination at the top left of the view, as far
   * as the content scrolls. A side it does not give keeps where the view
   * is, or starts at the edge of another sheet along the scrolling. The
   * backend is told the point then at the centre, as for any place. */
  function followLink(link: Link) {
    if (!scene || !area || !size) return;
    const { to } = link;
    const laid = continuous ? layout : layOut(scene, to.page);
    const sheet = laid?.sheets.find((sheet) =>
      sheet.pages.some(({ page }) => page === to.page),
    );
    if (!laid || !sheet) return;
    const box = sheet.pages.find(({ page }) => page === to.page)!.box;
    const here = continuous
      ? sheetUnder(centreOf())?.first === sheet.first
      : shown?.first === sheet.first;
    const within = (value: number, most: number) =>
      Math.min(Math.max(0, value), Math.max(0, most));
    const left = within(
      to.x !== null
        ? box.left + to.x * box.width
        : here || scrolling !== "horizontal"
          ? area.scrollLeft
          : sheet.box.left,
      laid.content.width - size.width,
    );
    const top = within(
      to.y !== null
        ? box.top + to.y * box.height
        : here || scrolling === "horizontal"
          ? area.scrollTop
          : sheet.box.top,
      laid.content.height - size.height,
    );
    const x = left + size.width / 2;
    const y = top + size.height / 2;
    const under = continuous
      ? sheetAt(laid, x, y, scrolling !== "horizontal")
      : sheet;
    const share = (offset: number, length: number) =>
      Math.round(Math.min(1, Math.max(0, offset / length)) * 10000) / 10000;
    const place: Place = {
      x: share(x - under.box.left, under.box.width),
      y: share(y - under.box.top, under.box.height),
    };
    act({ type: "followLink", page: under.first, place });
  }

  /** Asks for the part of each page in sight, rendered at the Zoom, when
   * the whole page is rendered with fewer pixels than the Zoom needs. */
  function refine() {
    if (!area || !size) return;
    const ratio = window.devicePixelRatio;
    const view = {
      left: area.scrollLeft,
      top: area.scrollTop,
      width: size.width,
      height: size.height,
    };
    for (const { page, box } of near.flatMap((sheet) => sheet.pages)) {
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
    // A drag of the page or of a scrollbar: the Autoscroll lets it.
    byHand();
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
    const editing = editShortcut(event);
    if (editing && annotating) {
      // Never the WebView's own undo.
      event.preventDefault();
      const can = editing.type === "undo" ? score?.canUndo : score?.canRedo;
      if (can) act(editing);
      return;
    }
    const picked = annotating ? kindShortcut(event) : null;
    if (picked) {
      event.preventDefault();
      choose(picked);
      return;
    }
    if (continuous && autoscrollShortcut(event)) {
      // Also keeps a focused button from reacting to Space.
      event.preventDefault();
      if (!event.repeat) toggleAutoscroll();
      return;
    }
    // Any other key may scroll the area: the Autoscroll lets it.
    byHand();
    const command = pageShortcut(event);
    if (!command) return;
    event.preventDefault();
    if (enabled(command)) act(command);
  }

  /** A focused button clicks when Space is released: Space is a shortcut,
   * continuously. */
  function onkeyup(event: KeyboardEvent) {
    if (
      continuous &&
      autoscrollShortcut(event) &&
      !ownsKey(event.target, event.key)
    ) {
      event.preventDefault();
    }
  }

  /** Ctrl+wheel zooms a step each time the wheel adds up to `WHEEL_STEP`.
   * Page by page, the wheel turns the page once it adds up to a step past
   * the edge. The listener is not passive, to keep these gestures from the
   * WebView. */
  function wheel(area: HTMLElement) {
    let zooming = 0;
    let pushing = 0;
    const onwheel = (event: WheelEvent) => {
      if (!event.ctrlKey) byHand();
      if (event.ctrlKey) {
        event.preventDefault();
        zooming += event.deltaY;
        if (Math.abs(zooming) < WHEEL_STEP) return;
        zoomBy({ type: zooming < 0 ? "zoomIn" : "zoomOut" }, inArea(event));
        zooming = 0;
        return;
      }
      if (scrolling === "horizontal" && event.deltaY !== 0) {
        // The wheel moves along the row; Shift+wheel up and down.
        event.preventDefault();
        if (event.shiftKey) glideBy(0, event.deltaY);
        else glideBy(event.deltaY, 0);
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

  /** Where a smooth scroll by the wheel is heading, until it settles: the
   * next notch adds to it. */
  let glide: { left: number; top: number } | null = null;

  /** Scrolls smoothly by (`left`, `top`), within the content. */
  function glideBy(left: number, top: number) {
    if (!area || !layout || !size) return;
    const from = glide ?? { left: area.scrollLeft, top: area.scrollTop };
    const within = (value: number, most: number) =>
      Math.min(Math.max(0, value), Math.max(0, most));
    glide = {
      left: within(from.left + left, layout.content.width - size.width),
      top: within(from.top + top, layout.content.height - size.height),
    };
    area.scrollTo({ ...glide, behavior: "smooth" });
  }

  /** Whether the sheet shown is seen to its bottom (`forward`) or its
   * top, Page by page. */
  function atEdge(forward: boolean): boolean {
    if (continuous || !layout || !size) return false;
    const top = area!.scrollTop;
    // A pixel of slack: scrolling stops on fractions.
    if (!forward) return top <= 1;
    return top + size.height >= layout.content.height - 1;
  }

  /** Moves through the pages in another way. */
  function scrollBy(next: Scrolling) {
    if (next !== scrolling) act({ type: "setScrolling", scrolling: next });
  }

  /** The choices of Pages per spread. */
  const PER_SPREAD = Array.from(
    { length: MAX_PAGES_PER_SPREAD },
    (_, index) => index + 1,
  );

  const SCROLLINGS: [Scrolling & IconName, string, string][] = [
    ["pageByPage", "Page by page", "Page by page: turn one spread at a time"],
    ["vertical", "Vertical", "Vertical: scroll the pages in a column"],
    ["horizontal", "Horizontal", "Horizontal: scroll the pages in a row"],
  ];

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

  const BUTTONS: [PageCommand["type"] & IconName, string][] = [
    ["firstPage", "First page"],
    ["previousPage", "Previous page"],
    ["nextPage", "Next page"],
    ["lastPage", "Last page"],
  ];
</script>

{#snippet icon(name: IconName)}
  <svg
    class="icon"
    class:filled={FILLED.has(name)}
    viewBox="0 0 24 24"
    aria-hidden="true"
  >
    <path d={ICONS[name]} />
  </svg>
{/snippet}

<svelte:window {onkeydown} {onkeyup} {onmousemove} {onmouseup} />

<section class="viewer" aria-label="Viewer">
  {#if !score}
    <h1>Viewer</h1>
    <p class="empty">Open a score from the Library.</p>
  {:else}
    <header class="bar">
      <h1 title={score.title}>{score.title}</h1>
      {#if pages !== null}
        <div class="group">
          <div class="seg">
            <button
              aria-label="Whole page"
              title="Whole page (Ctrl+0)"
              aria-pressed={shownZoom === "wholePage"}
              onclick={() => zoomTo("wholePage")}
            >
              {@render icon("wholePage")}
            </button>
            <button
              aria-label="Full width"
              title="Full width"
              aria-pressed={shownZoom === "fullWidth"}
              disabled={scrolling === "horizontal"}
              onclick={() => zoomTo("fullWidth")}
            >
              {@render icon("fullWidth")}
            </button>
          </div>
          <div class="seg">
            <button
              aria-label="Zoom out"
              title="Zoom out (Ctrl+minus)"
              disabled={target({ type: "zoomOut" }) === null}
              onclick={() => zoomBy({ type: "zoomOut" })}
            >
              {@render icon("minus")}
            </button>
            <span class="level">{Math.round(percent)} %</span>
            <button
              aria-label="Zoom in"
              title="Zoom in (Ctrl+plus)"
              disabled={target({ type: "zoomIn" }) === null}
              onclick={() => zoomBy({ type: "zoomIn" })}
            >
              {@render icon("plus")}
            </button>
          </div>
        </div>
        <div class="group">
          <div class="seg">
            {#each SCROLLINGS as [value, label, title] (value)}
              <button
                aria-label={label}
                {title}
                aria-pressed={scrolling === value}
                onclick={() => scrollBy(value)}
              >
                {@render icon(value)}
              </button>
            {/each}
          </div>
          <div class="seg" role="group" aria-label="Pages per spread">
            {#each PER_SPREAD as per (per)}
              {@const label =
                per === 1 ? "1 page per spread" : `${per} pages per spread`}
              <button
                class="digit"
                aria-label={label}
                title={label}
                aria-pressed={spreads.per === per}
                onclick={() => showPages(per)}
              >
                {per}
              </button>
            {/each}
          </div>
        </div>
        <div class="group">
          <div class="seg autoscroll" class:off={!continuous}>
            <button
              class="mode"
              aria-label="Autoscroll"
              aria-pressed={autoscrolling}
              title={noAutoscroll ?? "Autoscroll (Space)"}
              disabled={!continuous}
              onclick={toggleAutoscroll}
            >
              {@render icon(autoscrolling ? "pause" : "play")}
            </button>
            <label title={noAutoscroll ?? "Seconds per spread"}>
              <input
                type="number"
                min={MIN_SPREAD_TIME}
                max={MAX_SPREAD_TIME}
                step="1"
                aria-label="Seconds per spread"
                title={noAutoscroll ?? "Seconds per spread"}
                disabled={!continuous}
                value={score.spreadTime}
                onchange={setSpreadTime}
              />
              <span aria-hidden="true">s</span>
            </label>
          </div>
          <div class="seg">
            <button
              class="mode"
              aria-label="Annotate"
              aria-pressed={annotating}
              title={score.annotationsProblem ?? "Annotate the pages"}
              disabled={score.annotationsProblem !== null}
              onclick={toggleAnnotating}
            >
              {@render icon("annotate")}
            </button>
            <button
              aria-label="Hide annotations"
              aria-pressed={hidden}
              title={hidden ? "Show the annotations" : "Hide the annotations"}
              disabled={score.annotationsProblem !== null}
              onclick={toggleHidden}
            >
              {@render icon(hidden ? "eyeOff" : "eye")}
            </button>
          </div>
        </div>
        <div class="group turns">
          {#each BUTTONS as [type, label] (type)}
            {#if type === "nextPage"}
              {@const span =
                sheetPages.length > 1
                  ? `${sheetPages[0]}–${sheetPages.at(-1)}`
                  : `${sheetPages[0]}`}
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
              {@render icon(type)}
            </button>
          {/each}
        </div>
      {/if}
    </header>
    {#if pages !== null && annotating}
      <div class="tools">
        <div class="seg" role="group" aria-label="Annotation kind">
          {#each KINDS as [each, label, title] (each)}
            <button
              class="labelled"
              aria-pressed={kind === each}
              {title}
              onclick={() => choose(each)}
            >
              {@render icon(each)}
              <span>{label}</span>
            </button>
          {/each}
        </div>
        {#if kind === "pen"}
          <div class="seg" role="group" aria-label="Pen color">
            {#each COLORS as [each, name] (each)}
              <button
                class="ink"
                aria-pressed={color === each}
                aria-label={name}
                title="{name} pen"
                onclick={() => chooseColor(each)}
              >
                <span class="swatch" style:background={paint(each)}></span>
              </button>
            {/each}
          </div>
          <div class="seg" role="group" aria-label="Pen thickness">
            {#each THICKNESSES as [each, name] (each)}
              <button
                class="ink"
                aria-pressed={thickness === each}
                aria-label={name}
                title="{name} pen"
                onclick={() => chooseThickness(each)}
              >
                <!-- The width it draws on a page 2500 pixels wide. -->
                <span
                  class="swatch"
                  style:width="{widthOf(each, 2500)}px"
                  style:height="{widthOf(each, 2500)}px"
                  style:background={paint(color)}
                ></span>
              </button>
            {/each}
          </div>
        {:else}
          <p class="hint">
            {kind === "text"
              ? "Click a page to write on it"
              : "Drag over an annotation to remove it"}
          </p>
        {/if}
        <div class="seg end">
          <button
            aria-label="Undo"
            title="Undo (Ctrl+Z)"
            disabled={!score.canUndo}
            onclick={() => act({ type: "undo" })}
          >
            {@render icon("undo")}
          </button>
          <button
            aria-label="Redo"
            title="Redo (Ctrl+Y)"
            disabled={!score.canRedo}
            onclick={() => act({ type: "redo" })}
          >
            {@render icon("redo")}
          </button>
        </div>
      </div>
    {/if}
    {#if pages === null}
      <p class="error" role="alert">
        This score cannot be shown: {score.problem}
      </p>
    {:else}
      {#if score.annotationsProblem}
        <p class="error" role="alert">{score.annotationsProblem}</p>
      {/if}
      <!-- Focusable, so that the keyboard can scroll a zoomed page; the
           middle button drag is a mouse shortcut for the same scrolling. -->
      <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
      <div
        class="area"
        role="region"
        aria-label="Page"
        tabindex="0"
        class:panning={grab !== null}
        class:fit={!continuous && shownZoom === "wholePage"}
        class:vertical={scrolling === "vertical"}
        class:horizontal={scrolling === "horizontal"}
        bind:this={area}
        {onmousedown}
        {onscroll}
        {@attach measure}
        {@attach wheel}
      >
        {#if layout}
          <div
            class="content"
            style:width="{layout.content.width}px"
            style:height="{layout.content.height}px"
          >
            {#each near as sheet (sheet.first)}
              {#each sheet.pages as { page, box } (page)}
                {@const src = arrivedSrc.get(keyOf(page))}
                {@const region = sharpOver(page)}
                {#if !src}
                  <div
                    class="page"
                    style:left="{box.left}px"
                    style:top="{box.top}px"
                    style:width="{box.width}px"
                    style:height="{box.height}px"
                  ></div>
                {:else}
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
                {#each links.get(page) ?? [] as link, index (index)}
                  <button
                    class="link"
                    style:left="{box.left + link.area.left * box.width}px"
                    style:top="{box.top + link.area.top * box.height}px"
                    style:width="{(link.area.right - link.area.left) *
                      box.width}px"
                    style:height="{(link.area.bottom - link.area.top) *
                      box.height}px"
                    aria-label="Go to page {link.to.page}"
                    title="Go to page {link.to.page}"
                    onclick={() => followLink(link)}
                  ></button>
                {/each}
                <!-- After the Links, so as to sit above one in its corner. -->
                {@const music = page === spreads.music}
                {@const name = music
                  ? `Page ${page} is the first page of music`
                  : `Make page ${page} the first page of music`}
                <button
                  class="music"
                  style:left="{box.left}px"
                  style:top="{box.top}px"
                  aria-pressed={music}
                  aria-label={name}
                  title={name}
                  onclick={() => {
                    if (!music) act({ type: "setFirstPageOfMusic", page });
                  }}
                >
                  ♪
                </button>
                <PageAnnotations
                  {page}
                  {box}
                  annotations={hidden ? [] : (annotations.get(page) ?? [])}
                  {annotating}
                  {kind}
                  {color}
                  {thickness}
                  {act}
                />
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
        {#each resizing ? [] : wanted as shot (shot.src)}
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
    gap: 8px 20px;
  }

  .bar h1 {
    flex: 1 1 8em;
    min-width: 0;
    font-size: 1.05rem;
    font-weight: 600;
    line-height: 32px;
  }

  .group,
  .tools {
    display: flex;
    align-items: center;
    gap: 8px;
    flex: none;
  }

  /* A row of joined controls, the pressed one tinted rather than filled:
     only a mode under way (Annotating, the Autoscroll) is filled. */
  .seg {
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 2px;
    background: var(--button);
    border: 1px solid var(--border);
    border-radius: var(--radius);
  }

  .seg button,
  .turns button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    min-width: 30px;
    height: 28px;
    padding: 0 6px;
    border: 0;
    border-radius: 6px;
    background: transparent;
  }

  .seg button:hover:not(:disabled),
  .turns button:hover:not(:disabled) {
    background: var(--button-hover);
  }

  .seg button[aria-pressed="true"],
  .seg button[aria-pressed="true"]:hover:not(:disabled) {
    background: var(--selected-soft);
    color: var(--selected);
  }

  .seg button.mode[aria-pressed="true"],
  .seg button.mode[aria-pressed="true"]:hover:not(:disabled) {
    background: var(--selected);
    color: var(--selected-fg);
  }

  .seg button.digit {
    min-width: 26px;
    font-variant-numeric: tabular-nums;
  }

  .seg button.labelled {
    padding: 0 10px 0 8px;
  }

  .icon {
    width: 18px;
    height: 18px;
    flex: none;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  .icon.filled {
    fill: currentColor;
    stroke: none;
  }

  /* The Annotating tools: a row of their own, under the bar. */
  .tools {
    flex-wrap: wrap;
    padding: 6px 8px;
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    animation: rise 160ms var(--ease);
  }

  .tools .end {
    margin-left: auto;
  }

  .hint {
    margin: 0 4px;
    color: var(--muted);
    font-size: 0.9rem;
  }

  /* A Color or a Thickness of the Pen: a dot of it, ringed so that a dark
     one shows on a dark background. */
  .ink {
    width: 30px;
    padding: 0;
  }

  .seg .ink[aria-pressed="true"] {
    box-shadow: inset 0 0 0 2px var(--selected);
  }

  .swatch {
    display: block;
    width: 14px;
    height: 14px;
    border-radius: 50%;
    box-shadow: 0 0 0 1px color-mix(in srgb, var(--fg) 35%, transparent);
  }

  .autoscroll label {
    display: flex;
    align-items: center;
    gap: 2px;
    padding-right: 8px;
    color: var(--muted);
  }

  .autoscroll input {
    width: 3.6em;
    height: 28px;
    padding: 0 4px;
    border: 0;
    background: transparent;
    text-align: right;
    font-variant-numeric: tabular-nums;
  }

  .autoscroll.off label {
    opacity: 0.45;
  }

  .level {
    min-width: 3.6em;
    text-align: center;
    font-size: 0.9rem;
    font-variant-numeric: tabular-nums;
  }

  .turns {
    gap: 2px;
  }

  .position {
    margin: 0 6px;
    min-width: 4.5em;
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

  /* Continuously, the scrollbar along the pages stays, so that its coming
     and going does not change the size and render again. */
  .area.vertical {
    overflow-y: scroll;
  }

  .area.horizontal {
    overflow-x: scroll;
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

  /* A Link shows only under the pointer or the keyboard focus. */
  .link {
    position: absolute;
    min-width: 0;
    padding: 0;
    border: 0;
    border-radius: 2px;
    background: transparent;
  }

  .link:hover,
  :global(:root[data-focus-ring]) .link:focus-visible {
    background: color-mix(in srgb, var(--focus) 15%, transparent);
  }

  /* The ♪ of a page: coloured on the First page of music, barely seen on
     the others until the pointer or the keyboard focus comes. */
  .music {
    position: absolute;
    margin: 4px;
    min-width: 28px;
    padding: 2px 6px;
    font-size: 1rem;
    line-height: 1.2;
    opacity: 0.2;
  }

  .music:hover,
  :global(:root[data-focus-ring]) .music:focus-visible,
  .music[aria-pressed="true"] {
    opacity: 1;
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
