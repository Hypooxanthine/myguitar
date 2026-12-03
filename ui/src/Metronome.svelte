<!-- The metronome view and its keyboard shortcuts. -->
<script lang="ts">
  import { onDestroy } from "svelte";
  import { SvelteSet } from "svelte/reactivity";
  import type { Action, MetronomeView, Subdivision } from "./backend";
  import { type Command, commandKey, ownsKey, shortcut } from "./shortcuts";

  /** How long a button looks pressed after its shortcut. */
  const PRESSED_LOOK_MS = 150;
  const NUDGES = [-5, -1, 1, 5];
  const SUBDIVISIONS: [Subdivision, string][] = [
    ["Off", "None"],
    ["Two", "×2"],
    ["Three", "×3"],
    ["Four", "×4"],
  ];

  let {
    view,
    audioError,
    act,
  }: {
    view: MetronomeView;
    audioError: string | null;
    act: (action: Action) => void;
  } = $props();

  /** Commands whose button looks pressed because of their shortcut. */
  const pressed = new SvelteSet<string>();
  const timers = new Map<string, ReturnType<typeof setTimeout>>();
  onDestroy(() => timers.forEach(clearTimeout));

  function enabled(command: Command): boolean {
    return command.type !== "tap" || view.canTap;
  }

  /** A shortcut acts as a click on its button: same action, same look,
   * and nothing when the button is disabled. */
  function onkeydown(event: KeyboardEvent) {
    if (event.defaultPrevented || ownsKey(event.target, event.key)) return;
    const command = shortcut(event);
    if (!command) return;
    // Also keeps a focused button from reacting to Space.
    event.preventDefault();
    if (!enabled(command)) return;
    showPressed(commandKey(command));
    act(command);
  }

  /** A focused button clicks when Space is released: Space is a shortcut. */
  function onkeyup(event: KeyboardEvent) {
    if (event.key === " " && !ownsKey(event.target, event.key)) {
      event.preventDefault();
    }
  }

  function showPressed(key: string) {
    pressed.add(key);
    clearTimeout(timers.get(key));
    timers.set(
      key,
      setTimeout(() => pressed.delete(key), PRESSED_LOOK_MS),
    );
  }

  function signed(delta: number): string {
    return delta > 0 ? `+${delta}` : `${delta}`;
  }

  function numberOf(
    event: Event & { currentTarget: HTMLInputElement | HTMLSelectElement },
  ): number {
    return Number(event.currentTarget.value);
  }

  let beatNumbers = $derived(
    Array.from({ length: view.maxBeats }, (_, i) => i + 1),
  );
</script>

<svelte:window {onkeydown} {onkeyup} />

<section class="metronome" aria-labelledby="metronome-title">
  {#if audioError}
    <p class="error" role="alert">Sound unavailable: {audioError}</p>
  {/if}
  <h1 id="metronome-title">Metronome</h1>

  <p class="bpm">{view.bpm} BPM</p>
  <div class="row">
    {#each NUDGES as delta (delta)}
      <button
        class:pressed={pressed.has(`nudge${delta}`)}
        onclick={() => act({ type: "nudge", delta })}
      >
        {signed(delta)}
      </button>
    {/each}
    <button
      class:pressed={pressed.has("tap")}
      disabled={!view.canTap}
      title={view.canTap
        ? "Tap the tempo (T)"
        : "Stop the metronome to tap the tempo"}
      onclick={() => act({ type: "tap" })}
    >
      Tap
    </button>
  </div>
  <label class="slider">
    Tempo
    <input
      type="range"
      min={view.minBpm}
      max={view.maxBpm}
      value={view.bpm}
      aria-valuetext="{view.bpm} BPM"
      oninput={(event) => act({ type: "setTempo", bpm: numberOf(event) })}
    />
  </label>

  <hr />

  <div class="row">
    <label>
      Beats per bar
      <select
        value={view.beats}
        onchange={(event) =>
          act({
            type: "setSignature",
            beats: numberOf(event),
            unit: view.beatUnit,
          })}
      >
        {#each beatNumbers as beats (beats)}
          <option value={beats}>{beats}</option>
        {/each}
      </select>
    </label>
    <label>
      Beat unit
      <select
        value={view.beatUnit}
        onchange={(event) =>
          act({
            type: "setSignature",
            beats: view.beats,
            unit: numberOf(event),
          })}
      >
        {#each view.beatUnits as unit (unit)}
          <option value={unit}>{unit}</option>
        {/each}
      </select>
    </label>
  </div>
  <div class="row" role="group" aria-labelledby="subdivision-label">
    <span id="subdivision-label">Subdivision</span>
    {#each SUBDIVISIONS as [subdivision, label] (subdivision)}
      <button
        aria-pressed={view.subdivision === subdivision}
        onclick={() => act({ type: "setSubdivision", subdivision })}
      >
        {label}
      </button>
    {/each}
  </div>
  <div class="slider">
    <label for="volume">Volume</label>
    <input
      id="volume"
      type="range"
      min="0"
      max={view.maxVolume}
      value={view.volume}
      aria-valuetext="{view.volume}%"
      oninput={(event) => act({ type: "setVolume", percent: numberOf(event) })}
    />
    <output for="volume">{view.volume}%</output>
  </div>

  <hr />

  <div class="beats" aria-hidden="true">
    {#each beatNumbers.slice(0, view.beats) as beat (beat)}
      <span
        class="dot"
        class:lit={view.currentBeat === beat - 1}
        class:accent={beat === 1}
        data-testid="beat-dot"
      ></span>
    {/each}
  </div>
  <p>
    {view.currentBeat === null
      ? "Stopped"
      : `Beat ${view.currentBeat + 1} of ${view.beats}`}
  </p>
  <button
    class="transport"
    class:pressed={pressed.has("toggle")}
    title="Space"
    onclick={() => act({ type: "toggle" })}
  >
    {view.running ? "Stop" : "Start"}
  </button>
  <p class="help">
    Space: start/stop · Arrows: ±1 BPM · Shift + arrows: ±5 BPM · T: tap
  </p>
</section>
