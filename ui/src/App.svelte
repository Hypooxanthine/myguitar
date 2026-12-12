<!-- The application shell: tools panel and the open tool. -->
<script lang="ts">
  import Library from "./Library.svelte";
  import Metronome from "./Metronome.svelte";
  import ProgressDialog from "./ProgressDialog.svelte";
  import Viewer from "./Viewer.svelte";
  import type { Action, Progress, Send, ToolId, View } from "./backend";
  import type { Platform } from "./platform";
  import {
    type WalkCommand,
    fullscreenShortcut,
    held,
    ownsKey,
    walkButton,
    walkShortcut,
  } from "./shortcuts";

  /** How often the beat indicator refreshes while playing. */
  const REFRESH_MS = 15;
  /** How long an action runs before its progress shows, so that quick ones
   * do not flash a dialog. */
  const PROGRESS_DELAY_MS = 300;
  const TOOLS: [ToolId, string][] = [
    ["metronome", "Metronome"],
    ["library", "Library"],
    ["viewer", "Viewer"],
  ];

  let { send, platform }: { send: Send; platform: Platform } = $props();

  let view = $state<View | null>(null);
  /** Why the last action failed, if it did. */
  let failure = $state<string | null>(null);
  /** The action under way that reports its progress, if any. */
  let task = $state<{ progress: Progress; shown: boolean } | null>(null);
  let running = $derived(view?.metronome.running ?? false);
  /** How many steps of the History were walked, for the viewer to stop
   * its Autoscroll. */
  let walks = $state(0);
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
    // Cleared as an action starts, not as it ends: an action started
    // earlier, such as the selection of a double click, may end after
    // this one failed, and must not hide why.
    failure = null;
    try {
      view = await send(action, report);
    } catch (error) {
      failure = String(error);
    } finally {
      clearTimeout(timer);
      if (reporting) task = null;
    }
  }

  act({ type: "refresh" });

  /** Walks the History, unless a dialog, a menu or a long action holds
   * the window. The WebView never walks its own history. */
  function walk(command: WalkCommand, event: Event) {
    event.preventDefault();
    if (view?.tool && !busy && !held()) {
      walks += 1;
      act(command);
    }
  }

  /** Whether Escape is left to leave full screen: not taken by a dialog,
   * a menu, a text field or the Library's selection. */
  function escapes(event: KeyboardEvent): boolean {
    if (event.key !== "Escape" || event.defaultPrevented) return false;
    return !held() && !ownsKey(event.target, event.key);
  }

  function onkeydown(event: KeyboardEvent) {
    if (fullscreenShortcut(event)) {
      event.preventDefault();
      platform.toggleFullscreen();
      return;
    }
    if (escapes(event)) {
      platform.leaveFullscreen();
      return;
    }
    const command = walkShortcut(event);
    if (command) walk(command, event);
  }

  /** Before a menu closes on the press, which must not walk then. */
  function onpointerdowncapture(event: PointerEvent) {
    const command = walkButton(event.button);
    if (command) walk(command, event);
  }

  /** The WebView walks its own history when a side button is released. */
  function onmouseup(event: MouseEvent) {
    if (walkButton(event.button)) event.preventDefault();
  }

  $effect(() => {
    // While an import holds the backend, refreshing would only pile up.
    if (!running || busy) return;
    const timer = setInterval(() => act({ type: "refresh" }), REFRESH_MS);
    return () => clearInterval(timer);
  });
</script>

<svelte:window {onkeydown} {onpointerdowncapture} {onmouseup} />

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

{#snippet icon(tool: ToolId)}
  <svg
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.8"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
  >
    {#if tool === "metronome"}
      <path d="M9.5 3h5l4.5 18H5z" />
      <path d="M12 16 17 6" />
      <path d="M8 16h8" />
    {:else if tool === "viewer"}
      <path d="M6 3h9l4 4v14H6z" />
      <path d="M9 10h7M9 13h7M9 16h7" />
      <circle cx="10.5" cy="16" r="1.2" />
    {:else}
      <path d="M4 5a2 2 0 0 1 2-2h4v18H6a2 2 0 0 1-2-2z" />
      <path d="M10 3h8a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2h-8" />
      <path d="M13.5 8h3M13.5 12h3" />
    {/if}
  </svg>
{/snippet}

{#if failure}
  <p class="error app-error" role="alert">{failure}</p>
{/if}
{#if view}
  <div class="shell">
    <!-- Hidden, the panel narrows to a rail of the tools' icons. -->
    <nav class="panel" class:rail={!view.panelShown} aria-label="Tools">
      <div class="panel-head">
        {#if view.tool}
          {@render panelToggle(view.panelShown)}
        {/if}
        {#if view.panelShown}
          <span class="brand">myguitar</span>
        {/if}
      </div>
      {#each TOOLS as [tool, name] (tool)}
        <button
          class="tool"
          aria-current={view.tool === tool ? "page" : undefined}
          title={view.panelShown ? undefined : name}
          onclick={() => act({ type: "chooseTool", tool })}
        >
          {@render icon(tool)}
          <span class="name">{name}</span>
        </button>
      {/each}
    </nav>
    <main>
      {#if view.tool === null}
        <p class="welcome">Choose a tool in the side panel.</p>
      {:else}
        <!-- Keyed so that switching tools replays the entry animation. -->
        {#key view.tool}
          <div class="tool-view" class:fill={view.tool !== "metronome"}>
            {#if view.tool === "metronome"}
              <Metronome
                view={view.metronome}
                audioError={view.audioError}
                {act}
              />
            {:else if view.tool === "library" && view.library}
              <Library view={view.library} {act} {platform} />
            {:else if view.viewer}
              <Viewer view={view.viewer} {act} {walks} />
            {/if}
          </div>
        {/key}
      {/if}
    </main>
  </div>
{/if}
<!-- Last, to cover any other dialog. -->
{#if task?.shown}
  <ProgressDialog progress={task.progress} />
{/if}
