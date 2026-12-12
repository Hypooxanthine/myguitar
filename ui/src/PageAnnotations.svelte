<!-- The Annotations of one page, over it: shown, and while Annotating
     placed, edited, moved, drawn and erased. -->
<script module lang="ts">
  import { SvelteSet } from "svelte/reactivity";

  /** The Annotations the pass of the Eraser under way went over, on any
   * page: hidden until it ends, then removed as one step. */
  const erased = new SvelteSet<number>();
</script>

<script lang="ts">
  import { tick } from "svelte";
  import type {
    Action,
    AnnotationView,
    Color,
    Place,
    StrokeView,
    TextView,
    Thickness,
  } from "./backend";
  import { MAX_STROKE_POINTS } from "./backend";
  import type { Box } from "./layout";
  import type { AnnotationKind } from "./shortcuts";
  import { edgeBetween, paint, pathThrough, widthOf } from "./stroke";

  /** The size of an Annotation's text, in shares of its page's width: it
   * grows and shrinks with the page. */
  const TEXT_SHARE = 0.02;
  /** How close the Eraser must pass to a Stroke, in CSS pixels each side. */
  const ERASER_PX = 6;
  /** How far apart the Eraser looks along its way, in CSS pixels: a quick
   * pass jumps farther between two events. */
  const ERASER_STEP_PX = 3;
  /** How far the mouse moves an Annotation before it is a drag, in CSS
   * pixels. */
  const DRAG_PX = 3;
  /** How far an arrow key moves an Annotation, in shares of its page;
   * with Shift, five times as far. */
  const NUDGE = 0.01;

  let {
    page,
    box,
    annotations,
    annotating,
    kind = "text",
    color = "blue",
    thickness = "medium",
    act,
  }: {
    page: number;
    /** Where the page is laid out, in CSS pixels. */
    box: Box;
    annotations: AnnotationView[];
    annotating: boolean;
    /** What Annotating places on the page. */
    kind?: AnnotationKind;
    /** What the Pen draws a new Stroke in. */
    color?: Color;
    thickness?: Thickness;
    act: (action: Action) => void;
  } = $props();

  let notes = $derived(
    annotations.filter(
      (annotation): annotation is TextView =>
        annotation.kind === "text" && !erased.has(annotation.id),
    ),
  );
  let strokes = $derived(
    annotations.filter(
      (annotation): annotation is StrokeView =>
        annotation.kind === "stroke" && !erased.has(annotation.id),
    ),
  );

  /** The Annotation being written: a new one at a place, or one of the
   * page by its id. */
  let editing = $state<{ id: number | null; place: Place } | null>(null);
  /** An Annotation held by the mouse, and where it is dragged to. */
  let held = $state<{
    id: number;
    x: number;
    y: number;
    from: Place;
    place: Place;
    moved: boolean;
  } | null>(null);
  /** The Stroke being drawn, and whether it reached the edge of the page,
   * where it stops. */
  let drawing = $state<{
    pointer: number;
    points: Place[];
    out: boolean;
  } | null>(null);
  /** The pass of the Eraser this page started, and where it last looked. */
  let erasing: { pointer: number; x: number; y: number } | null = null;
  let field = $state<HTMLTextAreaElement>();

  // Starting or leaving Annotating, or another kind, drops what was under
  // way.
  $effect(() => {
    void annotating;
    void kind;
    editing = null;
    held = null;
    drawing = null;
  });

  const within = (share: number) => Math.min(1, Math.max(0, share));
  /** As finely as the backend keeps a place. */
  const round = (share: number) => Math.round(within(share) * 10000) / 10000;
  const rounded = ({ x, y }: Place) => ({ x: round(x), y: round(y) });

  function labelOf(annotation: TextView): string {
    return `Annotation on page ${page}: ${annotation.text}`;
  }

  /** Where an Annotation shows: where it is dragged, while it is. */
  function placeOf(annotation: TextView): Place {
    return held?.id === annotation.id ? held.place : annotation.place;
  }

  /** The points of a Stroke in pixels of the page. */
  function pixels(points: readonly Place[]): Place[] {
    return points.map(({ x, y }) => ({ x: x * box.width, y: y * box.height }));
  }

  async function edit(id: number | null, place: Place) {
    editing = { id, place };
    await tick();
    field?.focus();
  }

  /** Whether the click under way ends a writing, rather than starts one:
   * the field loses the focus as the button goes down. */
  let ending = false;

  /** The point of the page under the pointer, in shares, maybe off it. */
  function shareOf(event: MouseEvent, layer: Element): Place {
    const at = layer.getBoundingClientRect();
    return {
      x: (event.clientX - at.left) / box.width,
      y: (event.clientY - at.top) / box.height,
    };
  }

  function onlayerdown(event: PointerEvent) {
    if (kind === "text") {
      ending = document.activeElement instanceof HTMLTextAreaElement;
      return;
    }
    if (event.button !== 0) return;
    // Keeps the area from starting a selection.
    event.preventDefault();
    const layer = event.currentTarget as HTMLElement;
    layer.setPointerCapture?.(event.pointerId);
    if (kind === "pen") {
      const start = rounded(shareOf(event, layer));
      drawing = { pointer: event.pointerId, points: [start], out: false };
    } else {
      const { clientX: x, clientY: y } = event;
      erasing = { pointer: event.pointerId, x, y };
      erase(x, y);
    }
  }

  /** Draws on to where the pointer went, every point the WebView saw. */
  function onlayermove(event: PointerEvent) {
    if (erasing?.pointer === event.pointerId) {
      eraseTo(event.clientX, event.clientY);
      return;
    }
    if (drawing?.pointer !== event.pointerId) return;
    const layer = event.currentTarget as HTMLElement;
    const seen = event.getCoalescedEvents?.() ?? [];
    let { points, out } = drawing;
    for (const each of seen.length > 0 ? seen : [event]) {
      const last = points[points.length - 1];
      if (out || points.length > MAX_STROKE_POINTS) break;
      const share = shareOf(each, layer);
      const off = share.x < 0 || share.x > 1 || share.y < 0 || share.y > 1;
      const next = rounded(off ? edgeBetween(last, share) : share);
      out = off;
      if (next.x !== last.x || next.y !== last.y) points = [...points, next];
    }
    drawing = { ...drawing, points, out };
  }

  /** Releasing the pointer ends the Stroke, or the pass of the Eraser. */
  function onlayerup(event: PointerEvent) {
    if (erasing?.pointer === event.pointerId) {
      erasing = null;
      const ids = [...erased];
      erased.clear();
      if (ids.length > 0) act({ type: "eraseAnnotations", ids });
      return;
    }
    if (drawing?.pointer !== event.pointerId) return;
    const [place, ...points] = drawing.points;
    drawing = null;
    act({ type: "addStroke", page, place, points, color, thickness });
  }

  /** A pointer lost to the system draws nothing and erases nothing. */
  function onlayercancel(event: PointerEvent) {
    if (erasing?.pointer === event.pointerId) {
      erasing = null;
      erased.clear();
    }
    if (drawing?.pointer === event.pointerId) drawing = null;
  }

  /** Looks along the way from where the Eraser last looked to (`x`, `y`),
   * so that a quick pass misses nothing between two events. */
  function eraseTo(x: number, y: number) {
    if (!erasing) return;
    const steps = Math.ceil(
      Math.hypot(x - erasing.x, y - erasing.y) / ERASER_STEP_PX,
    );
    for (let step = 1; step <= steps; step++) {
      erase(
        erasing.x + ((x - erasing.x) * step) / steps,
        erasing.y + ((y - erasing.y) * step) / steps,
      );
    }
    erasing = { ...erasing, x, y };
  }

  /** Every Annotation under (`x`, `y`), on any page, is erased. */
  function erase(x: number, y: number) {
    for (const element of document.elementsFromPoint?.(x, y) ?? []) {
      const id = element.getAttribute("data-annotation");
      if (id !== null) erased.add(Number(id));
    }
  }

  /** A click on the page starts a new Annotation there, unless it ends
   * one being written. */
  function onclick(event: MouseEvent) {
    if (kind !== "text") return;
    if (ending) {
      ending = false;
      return;
    }
    const at = shareOf(event, event.currentTarget as HTMLElement);
    void edit(null, rounded(at));
  }

  /** Ends the writing: places, changes or removes the Annotation. */
  function end() {
    if (!editing || !field) return;
    const text = field.value;
    const { id, place } = editing;
    editing = null;
    if (id === null) {
      if (text.trim() !== "") {
        act({ type: "addAnnotation", page, place, text });
      }
      return;
    }
    const before = notes.find((annotation) => annotation.id === id);
    if (before && text.trim() !== before.text) {
      act({ type: "setAnnotationText", id, text });
    }
  }

  function onfieldkeydown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      event.preventDefault();
      field?.blur();
    }
  }

  function onmousedown(event: MouseEvent, annotation: TextView) {
    if (event.button !== 0) return;
    // Keeps the area from starting a selection or a pan.
    event.preventDefault();
    event.stopPropagation();
    const from = annotation.place;
    held = {
      id: annotation.id,
      x: event.clientX,
      y: event.clientY,
      from,
      place: from,
      moved: false,
    };
  }

  function onmousemove(event: MouseEvent) {
    if (!held) return;
    const dx = event.clientX - held.x;
    const dy = event.clientY - held.y;
    const moved = held.moved || Math.hypot(dx, dy) >= DRAG_PX;
    held = {
      ...held,
      moved,
      place: moved
        ? {
            x: round(held.from.x + dx / box.width),
            y: round(held.from.y + dy / box.height),
          }
        : held.from,
    };
  }

  /** A drag moves the Annotation; a click without one edits it. */
  function onmouseup(event: MouseEvent) {
    if (!held || event.button !== 0) return;
    const { id, from, place, moved } = held;
    held = null;
    if (!moved) {
      void edit(id, from);
    } else if (place.x !== from.x || place.y !== from.y) {
      act({ type: "moveAnnotation", id, place });
    }
  }

  /** The keyboard edits (Enter), moves (arrows) and removes (Delete) the
   * focused Annotation. */
  function onkeydown(event: KeyboardEvent, annotation: TextView) {
    const { id, place } = annotation;
    if (event.key === "Delete") {
      event.preventDefault();
      act({ type: "removeAnnotation", id });
      return;
    }
    const step = event.shiftKey ? NUDGE * 5 : NUDGE;
    const moves: Record<string, [number, number]> = {
      ArrowLeft: [-step, 0],
      ArrowRight: [step, 0],
      ArrowUp: [0, -step],
      ArrowDown: [0, step],
    };
    const by = moves[event.key];
    if (!by || event.ctrlKey || event.altKey || event.metaKey) return;
    // Keeps the area from scrolling and the page from turning.
    event.preventDefault();
    const to = { x: round(place.x + by[0]), y: round(place.y + by[1]) };
    if (to.x !== place.x || to.y !== place.y) {
      act({ type: "moveAnnotation", id, place: to });
    }
  }

  /** Delete removes the focused Stroke. */
  function onstrokekeydown(event: KeyboardEvent, stroke: StrokeView) {
    if (event.key !== "Delete") return;
    event.preventDefault();
    act({ type: "removeAnnotation", id: stroke.id });
  }

  /** Enter or Space on a focused Annotation edits it; the mouse is handled
   * on its own. */
  function onclicknote(event: MouseEvent, annotation: TextView) {
    if (event.detail === 0) void edit(annotation.id, annotation.place);
  }
</script>

<svelte:window {onmousemove} {onmouseup} />

<!-- Every Stroke of the page, and the one being drawn. -->
<svg
  class="strokes"
  class:erasing={annotating && kind === "eraser"}
  style:left="{box.left}px"
  style:top="{box.top}px"
  width={box.width}
  height={box.height}
>
  {#each strokes as stroke (stroke.id)}
    {@const d = pathThrough(pixels([stroke.place, ...stroke.points]))}
    {@const width = widthOf(stroke.thickness, box.width)}
    {#if annotating}
      <!-- What the Eraser finds: wider than the line. -->
      <path
        class="hit"
        {d}
        stroke-width={width + ERASER_PX * 2}
        data-annotation={stroke.id}
      />
      <path
        class="line"
        {d}
        stroke={paint(stroke.color)}
        stroke-width={width}
        role="button"
        tabindex="0"
        aria-label="Stroke on page {page}"
        aria-keyshortcuts="Delete"
        onkeydown={(event) => onstrokekeydown(event, stroke)}
      />
    {:else}
      <path
        class="line"
        {d}
        stroke={paint(stroke.color)}
        stroke-width={width}
        role="img"
        aria-label="Stroke on page {page}"
      />
    {/if}
  {/each}
  {#if drawing}
    <path
      class="line"
      d={pathThrough(pixels(drawing.points))}
      stroke={paint(color)}
      stroke-width={widthOf(thickness, box.width)}
    />
  {/if}
</svg>
{#if annotating && kind === "text"}
  {@render layer()}
{/if}
{#each notes as annotation (annotation.id)}
  {@const place = placeOf(annotation)}
  <div
    class="spot"
    style:left="{box.left + place.x * box.width}px"
    style:top="{box.top + place.y * box.height}px"
    style:font-size="{box.width * TEXT_SHARE}px"
    data-annotation={annotation.id}
  >
    {#if editing?.id === annotation.id}
      <!-- Shown by the field below. -->
    {:else if annotating}
      <button
        class="note"
        class:dragged={held?.id === annotation.id && held.moved}
        aria-label={labelOf(annotation)}
        title="Click to edit, drag to move, Delete to remove"
        onmousedown={(event) => onmousedown(event, annotation)}
        onclick={(event) => onclicknote(event, annotation)}
        onkeydown={(event) => onkeydown(event, annotation)}
      >
        <span class="text">{annotation.text}</span>
      </button><button
        class="remove"
        aria-label="Remove annotation on page {page}: {annotation.text}"
        title="Remove"
        onclick={() => act({ type: "removeAnnotation", id: annotation.id })}
      >
        ×
      </button>
    {:else}
      <div class="note" role="note" aria-label={labelOf(annotation)}>
        <span class="text">{annotation.text}</span>
      </div>
    {/if}
  </div>
{/each}
{#if editing}
  {@const before = notes.find(({ id }) => id === editing?.id)}
  <div
    class="spot"
    style:left="{box.left + editing.place.x * box.width}px"
    style:top="{box.top + editing.place.y * box.height}px"
    style:font-size="{box.width * TEXT_SHARE}px"
  >
    <textarea
      class="note"
      aria-label={editing.id === null
        ? `New annotation on page ${page}`
        : `Annotation on page ${page}`}
      maxlength="1000"
      rows="1"
      value={before?.text ?? ""}
      bind:this={field}
      onblur={end}
      onkeydown={onfieldkeydown}></textarea>
  </div>
{/if}
<!-- With the Pen or the Eraser, above the Annotations: every press on the
     page draws or erases. -->
{#if annotating && kind !== "text"}
  {@render layer()}
{/if}

{#snippet layer()}
  <!-- Placing, drawing and erasing are by pointer only: the keyboard has
       no point to give. -->
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div
    class="layer {kind}"
    style:left="{box.left}px"
    style:top="{box.top}px"
    style:width="{box.width}px"
    style:height="{box.height}px"
    onpointerdown={onlayerdown}
    onpointermove={onlayermove}
    onpointerup={onlayerup}
    onpointercancel={onlayercancel}
    {onclick}
  ></div>
{/snippet}

<style>
  /* Above the Links: a click while Annotating places an Annotation. */
  .layer {
    position: absolute;
    cursor: text;
  }

  .layer.pen {
    cursor: crosshair;
    touch-action: none;
  }

  .layer.eraser {
    cursor: cell;
    touch-action: none;
  }

  .strokes {
    position: absolute;
    overflow: visible;
    pointer-events: none;
    fill: none;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  .hit {
    stroke: transparent;
  }

  /* Only the Eraser finds the Strokes under the pointer. */
  .strokes.erasing .hit {
    pointer-events: stroke;
  }

  .line:focus-visible {
    outline: 2px solid #1d4ed8;
    outline-offset: 2px;
  }

  .spot {
    position: absolute;
    display: flex;
    align-items: flex-start;
    line-height: 1.25;
  }

  /* The same box shown, as a button, or written in. */
  .note {
    margin: 0;
    padding: 0.05em 0.2em;
    border: 1px solid transparent;
    border-radius: 0.2em;
    font: inherit;
    font-family: "Segoe Print", "Comic Sans MS", system-ui, sans-serif;
    line-height: inherit;
    color: #1d4ed8;
    background: rgb(255 255 255 / 0.7);
    text-align: left;
    box-sizing: border-box;
  }

  button.note {
    cursor: grab;
    min-height: 0;
    transition: none;
  }

  button.note:hover:not(:disabled) {
    background: rgb(255 255 255 / 0.9);
    border-color: #1d4ed8;
  }

  button.note:active:not(:disabled) {
    background: rgb(255 255 255 / 0.9);
    transform: none;
  }

  button.note.dragged {
    cursor: grabbing;
  }

  /* The lines as typed, never wrapped. */
  .text,
  textarea.note {
    white-space: pre;
  }

  textarea.note {
    field-sizing: content;
    min-width: 4em;
    resize: none;
    overflow: hidden;
    border-color: #1d4ed8;
    outline: none;
  }

  .remove {
    margin-left: 0.15em;
    padding: 0 0.3em;
    min-height: 0;
    font-size: 0.8em;
    line-height: 1.2;
    color: #1d4ed8;
    background: rgb(255 255 255 / 0.85);
  }
</style>
