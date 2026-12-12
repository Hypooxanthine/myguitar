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

  /** A wheel notch moves a slider one step, up raises, as the arrows do;
   * stepUp and stepDown keep it within its bounds. The page does not
   * scroll under the slider meanwhile. */
  function onSliderWheel(
    event: WheelEvent & { currentTarget: HTMLInputElement },
    set: (value: number) => void,
  ) {
    if (event.deltaY === 0) return;
    event.preventDefault();
    const slider = event.currentTarget;
    const before = slider.value;
    if (event.deltaY < 0) slider.stepUp();
    else slider.stepDown();
    if (slider.value !== before) set(Number(slider.value));
  }

  let beatNumbers = $derived(
    Array.from({ length: view.maxBeats }, (_, i) => i + 1),
  );
</script>

<svelte:window {onkeydown} {onkeyup} />

<section class="metronome" aria-labelledby="metronome-title">
  {#if audioError}
    <p class="error banner" role="alert">Sound unavailable: {audioError}</p>
  {/if}
  <h1 id="metronome-title">Metronome</h1>

  <div class="card hero">
    <p class="bpm">{view.bpm} BPM</p>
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
    <p class="status">
      {view.currentBeat === null
        ? "Stopped"
        : `Beat ${view.currentBeat + 1} of ${view.beats}`}
    </p>
    <button
      class="transport primary"
      class:running={view.running}
      class:pressed={pressed.has("toggle")}
      title="Space"
      onclick={() => act({ type: "toggle" })}
    >
      {view.running ? "Stop" : "Start"}
    </button>

    <div class="row nudges">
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
      <span class="name">Tempo</span>
      <input
        type="range"
        min={view.minBpm}
        max={view.maxBpm}
        value={view.bpm}
        aria-valuetext="{view.bpm} BPM"
        oninput={(event) => act({ type: "setTempo", bpm: numberOf(event) })}
        onwheel={(event) =>
          onSliderWheel(event, (bpm) => act({ type: "setTempo", bpm }))}
      />
    </label>
  </div>

  <div class="card settings">
    <div class="field">
      <span class="name" id="signature-label">Signature</span>
      <div class="signature" role="group" aria-labelledby="signature-label">
        <label>
          <span class="sr-only">Beats per bar</span>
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
        <span aria-hidden="true">/</span>
        <label>
          <span class="sr-only">Beat unit</span>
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
    </div>
    <div class="field">
      <span class="name" id="subdivision-label">Subdivision</span>
      <div class="segmented" role="group" aria-labelledby="subdivision-label">
        {#each SUBDIVISIONS as [subdivision, label] (subdivision)}
          <button
            aria-pressed={view.subdivision === subdivision}
            onclick={() => act({ type: "setSubdivision", subdivision })}
          >
            {label}
          </button>
        {/each}
      </div>
    </div>
    <div class="field">
      <label class="name" for="volume">Volume</label>
      <div class="slider">
        <input
          id="volume"
          type="range"
          min="0"
          max={view.maxVolume}
          value={view.volume}
          aria-valuetext="{view.volume}%"
          oninput={(event) =>
            act({ type: "setVolume", percent: numberOf(event) })}
          onwheel={(event) =>
            onSliderWheel(event, (percent) =>
              act({ type: "setVolume", percent }),
            )}
        />
        <output for="volume">{view.volume}%</output>
      </div>
    </div>
  </div>

  <p class="help">
    <kbd>Space</kbd> start/stop · <kbd>Arrows</kbd> ±1 BPM ·
    <kbd>Shift</kbd> + <kbd>Arrows</kbd> ±5 BPM · <kbd>T</kbd> tap
  </p>
</section>

<style>
  .metronome {
    display: flex;
    flex-direction: column;
    gap: 14px;
    max-width: 560px;
    margin-inline: auto;
  }

  h1 {
    margin-bottom: 0;
  }

  .banner {
    margin: 0;
    padding: 8px 12px;
    border-radius: var(--radius);
    background: var(--error-soft);
  }

  .hero {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    gap: 10px;
    padding: 20px;
  }

  .bpm {
    margin: 0;
    font-size: 3.4rem;
    font-weight: 750;
    line-height: 1.1;
    letter-spacing: -0.02em;
    font-variant-numeric: tabular-nums;
  }

  .beats {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 10px;
    min-height: 28px;
    align-items: center;
  }

  /* The light fades out slowly and comes on at once, like a lamp. */
  .dot {
    width: 20px;
    height: 20px;
    border-radius: 50%;
    border: 2px solid var(--border-strong);
    box-sizing: border-box;
    transition:
      background-color 260ms ease-out,
      transform 260ms ease-out,
      box-shadow 260ms ease-out;
  }

  .dot.accent {
    width: 26px;
    height: 26px;
  }

  .dot.lit {
    background: var(--selected);
    border-color: var(--selected);
    transform: scale(1.2);
    box-shadow: 0 0 12px color-mix(in srgb, var(--selected) 60%, transparent);
    transition-duration: 30ms;
  }

  .dot.lit.accent {
    background: var(--accent);
    border-color: var(--accent);
    box-shadow: 0 0 14px color-mix(in srgb, var(--accent) 70%, transparent);
  }

  .status {
    margin: 0;
    color: var(--muted);
    font-size: 0.9rem;
    font-variant-numeric: tabular-nums;
  }

  .transport {
    font-size: 1.2rem;
    min-width: 160px;
    min-height: 46px;
    border-radius: 999px;
    margin: 4px 0;
  }

  .transport.running {
    background: var(--fg);
    border-color: var(--fg);
    color: var(--bg);
  }

  .transport.running:hover:not(:disabled) {
    background: color-mix(in srgb, var(--fg) 85%, var(--bg));
  }

  .nudges {
    justify-content: center;
    margin: 4px 0 0;
  }

  .nudges button {
    min-width: 48px;
    font-variant-numeric: tabular-nums;
  }

  .slider {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
  }

  .slider input {
    flex: 1;
    min-width: 0;
  }

  .hero .slider {
    max-width: 400px;
  }

  .name {
    color: var(--muted);
    font-size: 0.9rem;
  }

  .settings {
    display: grid;
    grid-template-columns: max-content 1fr;
    align-items: center;
    gap: 14px 20px;
  }

  .field {
    display: contents;
  }

  .signature {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .segmented {
    display: inline-flex;
    justify-self: start;
    padding: 3px;
    gap: 2px;
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 10px;
  }

  .segmented button {
    border-color: transparent;
    background: transparent;
    min-width: 56px;
    padding: 4px 10px;
    border-radius: 7px;
  }

  .segmented button:hover:not(:disabled) {
    border-color: transparent;
    background: var(--button-hover);
  }

  output {
    min-width: 3.5em;
    text-align: right;
    font-variant-numeric: tabular-nums;
  }

  .help {
    margin: 0;
    line-height: 2;
  }

  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
</style>
