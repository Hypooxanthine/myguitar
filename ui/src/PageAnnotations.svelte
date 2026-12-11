<!-- The Annotations of one page, over it: shown, and while Annotating
     placed, edited, moved and removed. -->
<script lang="ts">
  import { tick } from "svelte";
  import type { Action, AnnotationView, Place } from "./backend";
  import type { Box } from "./layout";

  /** The size of an Annotation's text, in shares of its page's width: it
   * grows and shrinks with the page. */
  const TEXT_SHARE = 0.02;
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
    act,
  }: {
    page: number;
    /** Where the page is laid out, in CSS pixels. */
    box: Box;
    annotations: AnnotationView[];
    annotating: boolean;
    act: (action: Action) => void;
  } = $props();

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
  let field = $state<HTMLTextAreaElement>();

  // Leaving Annotating drops what was being written but not ended.
  $effect(() => {
    if (!annotating) {
      editing = null;
      held = null;
    }
  });

  const within = (share: number) => Math.min(1, Math.max(0, share));
  /** As finely as the backend keeps a place. */
  const round = (share: number) => Math.round(within(share) * 10000) / 10000;

  function labelOf(annotation: AnnotationView): string {
    return `Annotation on page ${page}: ${annotation.text}`;
  }

  /** Where an Annotation shows: where it is dragged, while it is. */
  function placeOf(annotation: AnnotationView): Place {
    return held?.id === annotation.id ? held.place : annotation.place;
  }

  async function edit(id: number | null, place: Place) {
    editing = { id, place };
    await tick();
    field?.focus();
  }

  /** Whether the click under way ends a writing, rather than starts one:
   * the field loses the focus as the button goes down. */
  let ending = false;

  function onlayerdown() {
    ending = document.activeElement instanceof HTMLTextAreaElement;
  }

  /** A click on the page starts a new Annotation there, unless it ends
   * one being written. */
  function onclick(event: MouseEvent) {
    if (ending) {
      ending = false;
      return;
    }
    const layer = (event.currentTarget as HTMLElement).getBoundingClientRect();
    void edit(null, {
      x: round((event.clientX - layer.left) / box.width),
      y: round((event.clientY - layer.top) / box.height),
    });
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
    const before = annotations.find((annotation) => annotation.id === id);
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

  function onmousedown(event: MouseEvent, annotation: AnnotationView) {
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
  function onkeydown(event: KeyboardEvent, annotation: AnnotationView) {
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

  /** Enter or Space on a focused Annotation edits it; the mouse is handled
   * on its own. */
  function onclicknote(event: MouseEvent, annotation: AnnotationView) {
    if (event.detail === 0) void edit(annotation.id, annotation.place);
  }
</script>

<svelte:window {onmousemove} {onmouseup} />

{#if annotating}
  <!-- Creating is by mouse only: the keyboard has no point to give. -->
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div
    class="layer"
    style:left="{box.left}px"
    style:top="{box.top}px"
    style:width="{box.width}px"
    style:height="{box.height}px"
    onmousedown={onlayerdown}
    {onclick}
  ></div>
{/if}
{#each annotations as annotation (annotation.id)}
  {@const place = placeOf(annotation)}
  <div
    class="spot"
    style:left="{box.left + place.x * box.width}px"
    style:top="{box.top + place.y * box.height}px"
    style:font-size="{box.width * TEXT_SHARE}px"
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
  {@const before = annotations.find(({ id }) => id === editing?.id)}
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

<style>
  /* Above the Links: a click while Annotating places an Annotation. */
  .layer {
    position: absolute;
    cursor: text;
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
