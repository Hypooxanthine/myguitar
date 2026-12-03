<!-- Shows what an import will do and lets the user adjust it before it
     happens. Every change goes to the backend, which recomputes the plan. -->
<script lang="ts">
  import type { ImportView, LibraryAction } from "./backend";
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
        </li>
      {/each}
    </ul>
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
    justify-content: space-between;
    gap: 16px;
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
