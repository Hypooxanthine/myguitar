<!-- The application shell: tools panel and the open tool. -->
<script lang="ts">
  import Library from "./Library.svelte";
  import Metronome from "./Metronome.svelte";
  import ProgressDialog from "./ProgressDialog.svelte";
  import type { Action, Progress, Send, ToolId, View } from "./backend";
  import type { Platform } from "./platform";

  /** How often the beat indicator refreshes while playing. */
  const REFRESH_MS = 15;
  /** How long an action runs before its progress shows, so that quick ones
   * do not flash a dialog. */
  const PROGRESS_DELAY_MS = 300;
  const TOOLS: [ToolId, string][] = [
    ["metronome", "Metronome"],
    ["library", "Library"],
  ];

  let { send, platform }: { send: Send; platform: Platform } = $props();

  let view = $state<View | null>(null);
  /** Why the last action failed, if it did. */
  let failure = $state<string | null>(null);
  /** The action under way that reports its progress, if any. */
  let task = $state<{ progress: Progress; shown: boolean } | null>(null);
  let running = $derived(view?.metronome.running ?? false);
  let busy = $derived(task !== null);

  async function act(action: Action) {
    let reporting = false;
    let late = false;
    const timer = setTimeout(() => {
      late = true;
      if (reporting) task = { ...task!, shown: true };
    }, PROGRESS_DELAY_MS);
    const report = (progress: Progress) => {
      reporting = true;
      task = { progress, shown: late };
    };
    try {
      view = await send(action, report);
      failure = null;
    } catch (error) {
      failure = String(error);
    } finally {
      clearTimeout(timer);
      if (reporting) task = null;
    }
  }

  act({ type: "refresh" });

  $effect(() => {
    // While an import holds the backend, refreshing would only pile up.
    if (!running || busy) return;
    const timer = setInterval(() => act({ type: "refresh" }), REFRESH_MS);
    return () => clearInterval(timer);
  });
</script>

{#snippet panelToggle(shown: boolean)}
  {@const label = shown ? "Hide tools" : "Show tools"}
  <button
    class="menu"
    aria-label={label}
    aria-expanded={shown}
    title={label}
    onclick={() => act({ type: "togglePanel" })}
  >
    ☰
  </button>
{/snippet}

{#if failure}
  <p class="error" role="alert">{failure}</p>
{/if}
{#if view}
  <div class="shell">
    {#if view.panelShown}
      <nav class="panel" aria-label="Tools">
        {#if view.tool}
          {@render panelToggle(true)}
        {/if}
        {#each TOOLS as [tool, name] (tool)}
          <button
            class="tool"
            aria-current={view.tool === tool ? "page" : undefined}
            onclick={() => act({ type: "chooseTool", tool })}
          >
            {name}
          </button>
        {/each}
      </nav>
    {/if}
    <main>
      {#if view.tool === null}
        <p>Choose a tool in the side panel.</p>
      {:else}
        {#if !view.panelShown}
          {@render panelToggle(false)}
        {/if}
        {#if view.tool === "metronome"}
          <Metronome view={view.metronome} audioError={view.audioError} {act} />
        {:else if view.library}
          <Library view={view.library} {act} {platform} />
        {/if}
      {/if}
    </main>
  </div>
{/if}
<!-- Last, to cover any other dialog. -->
{#if task?.shown}
  <ProgressDialog progress={task.progress} />
{/if}
