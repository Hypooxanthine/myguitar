<!-- A context menu at a point: arrow keys move, Enter chooses, Escape or a
     click elsewhere closes. -->
<script lang="ts" module>
  export interface MenuItem {
    label: string;
    /** The key that does the same from the list, shown as a hint. */
    shortcut?: string;
    /** Shown but not chosen: it does not apply here. */
    disabled?: boolean;
    onselect: () => void;
  }
</script>

<script lang="ts">
  import { onMount } from "svelte";

  let {
    label,
    x,
    y,
    items,
    onclose,
  }: {
    label: string;
    x: number;
    y: number;
    items: MenuItem[];
    onclose: () => void;
  } = $props();

  let menu: HTMLElement;
  // Where the menu is drawn once measured; at the point until then.
  let placed = $state<{ left: number; top: number } | null>(null);

  /** Past the window's edge, the menu opens on the other side of the point. */
  function fit(at: number, size: number, room: number): number {
    return at + size <= room ? at : Math.max(0, at - size);
  }

  function entries(): HTMLElement[] {
    return [...menu.querySelectorAll<HTMLElement>("[role=menuitem]")];
  }

  onMount(() => {
    const { width, height } = menu.getBoundingClientRect();
    placed = {
      left: fit(x, width, window.innerWidth),
      top: fit(y, height, window.innerHeight),
    };
    entries()[0]?.focus();
  });

  function choose(item: MenuItem) {
    if (item.disabled) return;
    onclose();
    item.onselect();
  }

  function onkeydown(event: KeyboardEvent) {
    const all = entries();
    const at = all.indexOf(document.activeElement as HTMLElement);
    const moves: Record<string, number> = {
      ArrowDown: at + 1,
      ArrowUp: at - 1,
      Home: 0,
      End: all.length - 1,
    };
    if (event.key in moves) {
      event.preventDefault();
      const next = (moves[event.key] + all.length) % all.length;
      all[next].focus();
    } else if (event.key === "Escape" || event.key === "Tab") {
      event.preventDefault();
      onclose();
    }
  }

  function onpointerdown(event: PointerEvent) {
    if (!menu.contains(event.target as Node)) onclose();
  }
</script>

<svelte:window {onpointerdown} />

<div
  bind:this={menu}
  class="menu"
  role="menu"
  tabindex="-1"
  aria-label={label}
  style:left="{placed?.left ?? x}px"
  style:top="{placed?.top ?? y}px"
  {onkeydown}
>
  {#each items as item (item.label)}
    <!-- aria-disabled, not disabled: it stays reachable with the arrows. -->
    <button
      role="menuitem"
      tabindex="-1"
      aria-disabled={item.disabled ?? false}
      onclick={() => choose(item)}
    >
      <span>{item.label}</span>
      {#if item.shortcut}<kbd>{item.shortcut}</kbd>{/if}
    </button>
  {/each}
</div>

<style>
  .menu {
    position: fixed;
    z-index: 5;
    display: flex;
    flex-direction: column;
    min-width: 200px;
    padding: 5px;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 10px;
    box-shadow: var(--shadow-high);
    animation: pop 110ms var(--ease);
    transform-origin: top left;
  }

  button {
    display: flex;
    justify-content: space-between;
    gap: 16px;
    border: none;
    border-radius: 6px;
    background: none;
    text-align: left;
    padding: 6px 10px;
  }

  button:hover:not(:disabled),
  button:focus {
    background: var(--button-hover);
    outline: none;
  }

  button:active:not(:disabled) {
    transform: none;
  }

  button[aria-disabled="true"] {
    opacity: 0.5;
  }

  kbd {
    color: var(--muted);
    border: none;
    background: none;
    padding: 0;
  }
</style>
