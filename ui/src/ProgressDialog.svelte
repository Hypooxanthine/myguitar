<!-- Shows how far a long step of an import or a reimport has gone. Nothing else can be
     done meanwhile: it covers the window and swallows every key. -->
<script lang="ts">
  import type { Progress } from "./backend";
  import Modal from "./Modal.svelte";

  let { progress }: { progress: Progress } = $props();

  let title = $derived(
    {
      searching: "Looking for PDF files…",
      reviewing: "Reviewing files",
      importing: "Importing scores",
      reimporting: "Reimporting scores",
    }[progress.type],
  );

  function percent(done: number, total: number): number {
    return total === 0 ? 100 : Math.floor((done * 100) / total);
  }

  /** Runs before the other dialogs' keys, which must not act. */
  function onkeydowncapture(event: KeyboardEvent) {
    event.preventDefault();
    event.stopPropagation();
  }
</script>

<svelte:window {onkeydowncapture} />

<Modal {title} onclose={() => {}}>
  {#if progress.type === "searching"}
    <progress aria-label={title}></progress>
    <p>{progress.found} found</p>
  {:else}
    <progress aria-label={title} value={progress.done} max={progress.total}
    ></progress>
    <p>
      {progress.done} / {progress.total} ({percent(
        progress.done,
        progress.total,
      )}%)
    </p>
  {/if}
</Modal>

<style>
  progress {
    width: 100%;
    height: 8px;
  }

  p {
    margin: 6px 0 0;
    color: var(--muted);
    font-size: 0.9rem;
    font-variant-numeric: tabular-nums;
  }
</style>
