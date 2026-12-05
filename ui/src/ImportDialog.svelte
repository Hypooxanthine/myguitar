<!-- Shows what an import will do and lets the user adjust it before it
     happens. Every change goes to the backend, which recomputes the plan. -->
<script lang="ts">
  import type {
    ImportView,
    LibraryAction,
    Relevance,
    SuggestedTagView,
  } from "./backend";
  import Modal from "./Modal.svelte";
  import TagInput from "./TagInput.svelte";

  let {
    plan,
    known,
    act,
  }: {
    plan: ImportView;
    /** Every tag of the library, for completion. */
    known: string[];
    act: (action: LibraryAction) => void;
  } = $props();

  const count = (n: number, one: string, many: string) =>
    `${n} ${n === 1 ? one : many}`;

  /** The relevance levels, from the fewest suggestions to the most. */
  const levels: [Relevance, string][] = [
    ["few", "Few"],
    ["balanced", "Balanced"],
    ["many", "Many"],
  ];

  /** Whether every item it is suggested for accepted it. */
  const done = (suggested: SuggestedTagView) =>
    suggested.accepted === suggested.items;
</script>

<Modal
  title="Import {count(plan.items.length, 'file', 'files')}"
  onclose={() => act({ type: "cancelImport" })}
  wide
>
  {#if plan.items.length === 0}
    <p>No PDF file found.</p>
  {:else}
    <ul class="items" aria-label="Files">
      {#each plan.items as item, index (item.source)}
        <li class:muted={!item.selectable}>
          <label title={item.source}>
            <input
              type="checkbox"
              checked={item.selected}
              disabled={!item.selectable}
              onchange={() => act({ type: "toggleImportItem", index })}
            />
            {item.title}
          </label>
          <span class="detail">
            {item.note ?? item.tags.join(" · ")}
          </span>
          {#if item.suggestedTitle !== null}
            <div class="suggestions">
              <label>
                <input
                  type="checkbox"
                  checked={item.titleUsed}
                  onchange={() =>
                    act({
                      type: "useImportTitle",
                      index,
                      used: !item.titleUsed,
                    })}
                />
                Printed title “{item.suggestedTitle}”
              </label>
            </div>
          {/if}
          {#if item.suggestions.length > 0}
            <div
              class="suggestions"
              role="group"
              aria-label="Tag suggestions for {item.title}"
            >
              {#each item.suggestions as suggestion (suggestion.tag)}
                <label>
                  <input
                    type="checkbox"
                    checked={suggestion.accepted}
                    onchange={() =>
                      act({
                        type: "acceptSuggestion",
                        index,
                        tag: suggestion.tag,
                        accepted: !suggestion.accepted,
                      })}
                  />
                  {suggestion.tag}
                  {#if suggestion.category}
                    <span class="hint">({suggestion.category})</span>
                  {/if}
                </label>
              {/each}
            </div>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
  {#if plan.suggestedTitles > 0}
    {@const used = plan.titlesUsed === plan.suggestedTitles}
    <p class="titles">
      {count(plan.suggestedTitles, "file prints", "files print")} another title.
      <!-- Stays once used, so that the keyboard focus stays too. -->
      <button
        aria-disabled={used}
        onclick={() => {
          if (!used) act({ type: "useImportTitles" });
        }}
      >
        {used ? "Printed titles used" : "Use the printed titles"}
      </button>
    </p>
  {/if}
  {#if plan.unreadable > 0}
    <p role="status">
      {count(plan.unreadable, "item", "items")} could not be read.
    </p>
  {/if}

  <TagInput
    label="Add tags to all"
    tags={plan.extra}
    {known}
    onchange={(tags) => act({ type: "setImportTags", tags })}
  />

  {#if plan.hasSuggestions}
    <div class="suggested-head">
      <h3 id="suggested-heading">Tag suggestions</h3>
      <div
        class="relevance"
        role="radiogroup"
        aria-labelledby="relevance-label"
      >
        <span id="relevance-label">Relevance</span>
        {#each levels as [value, name] (value)}
          <label>
            <input
              type="radio"
              name="relevance"
              checked={plan.relevance === value}
              onchange={() => act({ type: "setRelevance", relevance: value })}
            />
            {name}
          </label>
        {/each}
      </div>
    </div>
    {#if plan.suggested.length === 0}
      <p class="hint">No tag suggestion at this level.</p>
    {/if}
    <ul class="suggested" aria-labelledby="suggested-heading">
      {#each plan.suggested as suggested (suggested.tag)}
        <li>
          <span class="tag">
            {suggested.tag}
            {#if suggested.category}
              <span class="hint">({suggested.category})</span>
            {/if}
          </span>
          <span class="hint">{count(suggested.items, "file", "files")}</span>
          <!-- Stays once accepted, so that the keyboard focus stays too. -->
          <button
            aria-disabled={done(suggested)}
            aria-label={done(suggested)
              ? `“${suggested.tag}” accepted for its ${count(suggested.items, "file", "files")}`
              : `Accept “${suggested.tag}” for its ${count(suggested.items, "file", "files")}`}
            onclick={() => {
              if (!done(suggested))
                act({ type: "acceptSuggestionForAll", tag: suggested.tag });
            }}
          >
            {done(suggested) ? "Accepted" : "Accept for all"}
          </button>
        </li>
      {/each}
    </ul>
  {/if}

  {#if plan.proposals.length > 0}
    <h3>Similar tags</h3>
    {#each plan.proposals as proposal (proposal.tag)}
      <fieldset class="proposal">
        <legend>{proposal.tag}</legend>
        <div class="options">
          <label>
            <input
              type="radio"
              name="proposal-{proposal.tag}"
              checked={proposal.choice === null}
              onchange={() =>
                act({ type: "chooseTag", tag: proposal.tag, choice: null })}
            />
            Keep “{proposal.tag}”
          </label>
          {#each proposal.candidates as candidate (candidate)}
            <label>
              <input
                type="radio"
                name="proposal-{proposal.tag}"
                checked={proposal.choice === candidate}
                onchange={() =>
                  act({
                    type: "chooseTag",
                    tag: proposal.tag,
                    choice: candidate,
                  })}
              />
              Use “{candidate}”
            </label>
          {/each}
        </div>
      </fieldset>
    {/each}
  {/if}

  <div class="buttons">
    <button onclick={() => act({ type: "cancelImport" })}>Cancel</button>
    <button
      class="primary"
      disabled={plan.selected === 0}
      onclick={() => act({ type: "confirmImport" })}
    >
      Import {plan.selected}
    </button>
  </div>
</Modal>

<style>
  .items {
    list-style: none;
    padding: 0;
    margin: 0;
    max-height: 40vh;
    overflow: auto;
    border: 1px solid var(--border);
    border-radius: var(--radius);
  }

  .items li {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: 2px 16px;
    padding: 5px 10px;
  }

  .items li + li {
    border-top: 1px solid var(--border);
  }

  .items label {
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }

  .suggestions {
    flex-basis: 100%;
    display: flex;
    flex-wrap: wrap;
    gap: 2px 16px;
    padding-left: 24px;
    font-size: 0.85rem;
  }

  .hint {
    color: var(--muted);
    font-size: 0.85rem;
  }

  .suggested {
    list-style: none;
    padding: 0;
    margin: 0;
    max-height: 25vh;
    overflow: auto;
  }

  .suggested li {
    display: grid;
    grid-template-columns: 1fr auto 8em;
    align-items: center;
    gap: 16px;
    padding: 2px 0;
    border-top: 1px solid var(--border);
  }

  .suggested li > :last-child {
    justify-self: end;
    white-space: nowrap;
  }

  .suggested-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 16px;
  }

  .relevance {
    display: flex;
    gap: 12px;
    font-size: 0.85rem;
  }

  .relevance > span {
    color: var(--muted);
  }

  .titles {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
  }

  .titles button[aria-disabled="true"],
  .suggested button[aria-disabled="true"] {
    color: var(--muted);
    cursor: default;
  }

  .muted {
    color: var(--muted);
  }

  .detail {
    color: var(--muted);
    font-size: 0.85rem;
    text-align: right;
  }

  h3 {
    font-size: 1rem;
    margin: 12px 0 4px;
  }

  /* Two columns: the tag on the left, its options on the right, which wrap
     within their own column. */
  .proposal {
    border: none;
    border-top: 1px solid var(--border);
    padding: 4px 0;
    margin: 0;
  }

  .proposal legend {
    float: left;
    width: 160px;
    padding: 0;
    font-weight: 600;
    overflow-wrap: anywhere;
  }

  .options {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 16px;
    margin-left: 176px;
  }

  .buttons {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 16px;
  }
</style>
