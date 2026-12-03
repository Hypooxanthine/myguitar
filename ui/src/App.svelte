<!-- The application shell: tools panel and the open tool. -->
<script lang="ts">
  import Library from "./Library.svelte";
  import Metronome from "./Metronome.svelte";
  import type { Action, Send, ToolId, View } from "./backend";
  import type { Platform } from "./platform";

  /** How often the beat indicator refreshes while playing. */
  const REFRESH_MS = 15;
  const TOOLS: [ToolId, string][] = [
    ["metronome", "Metronome"],
    ["library", "Library"],
  ];

  let { send, platform }: { send: Send; platform: Platform } = $props();

  let view = $state<View | null>(null);
  /** Why the last action failed, if it did. */
  let failure = $state<string | null>(null);
  let running = $derived(view?.metronome.running ?? false);

  async function act(action: Action) {
    try {
      view = await send(action);
      failure = null;
    } catch (error) {
      failure = String(error);
    }
  }

  act({ type: "refresh" });

  $effect(() => {
    if (!running) return;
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
