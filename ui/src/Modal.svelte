<!-- A modal dialog: keeps the focus inside, closes with Escape and gives
     the focus back on close. Focuses `[data-autofocus]`, else the first
     control, its text selected. -->
<script lang="ts">
  import { onMount, type Snippet } from "svelte";

  let {
    title,
    onclose,
    wide = false,
    children,
  }: {
    title: string;
    onclose: () => void;
    /** For content that needs room, such as long lists of choices. */
    wide?: boolean;
    children: Snippet;
  } = $props();

  const id = $props.id();
  let box: HTMLElement;

  const FOCUSABLE =
    "button:not([disabled]), input:not([disabled]), select:not([disabled])";

  function focusables(): HTMLElement[] {
    return [...box.querySelectorAll<HTMLElement>(FOCUSABLE)];
  }

  onMount(() => {
    const before = document.activeElement as HTMLElement | null;
    const first =
      box.querySelector<HTMLElement>("[data-autofocus]") ?? focusables()[0];
    first?.focus();
    // A field filled in advance is replaced by typing, as in the explorer.
    if (first instanceof HTMLInputElement) first.select();
    return () => before?.focus();
  });

  function onkeydown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      event.preventDefault();
      onclose();
    } else if (event.key === "Tab") {
      const items = focusables();
      const first = items[0];
      const last = items[items.length - 1];
      if (event.shiftKey && document.activeElement === first) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault();
        first.focus();
      }
    }
  }
</script>

<svelte:window {onkeydown} />

<div class="backdrop">
  <div
    bind:this={box}
    class="dialog"
    class:wide
    role="dialog"
    aria-modal="true"
    aria-labelledby={id}
  >
    <h2 {id}>{title}</h2>
    {@render children()}
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    display: grid;
    place-items: center;
    background: rgb(20 12 6 / 0.45);
    z-index: 10;
    animation: fade 140ms ease-out;
  }

  .dialog {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 14px;
    box-shadow: var(--shadow-high);
    padding: 18px 22px;
    min-width: 340px;
    max-width: min(640px, 92vw);
    max-height: 88vh;
    box-sizing: border-box;
    overflow: auto;
    animation: pop 160ms var(--ease);
  }

  .wide {
    max-width: min(960px, 92vw);
  }

  h2 {
    font-size: 1.15rem;
    margin: 0 0 12px;
    overflow-wrap: anywhere;
  }
</style>
