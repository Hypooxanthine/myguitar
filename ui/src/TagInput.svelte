<!-- Edits a list of tags: each shown with a remove button, new ones typed
     with completion from the known tags. Enter, a comma or leaving the
     field adds what was typed. The backend cleans and checks every name. -->
<script lang="ts">
  let {
    label,
    tags,
    known,
    onchange,
    text = $bindable(""),
  }: {
    label: string;
    tags: string[];
    known: string[];
    onchange: (tags: string[]) => void;
    /** What is typed and not added yet. */
    text?: string;
  } = $props();

  const id = $props.id();

  const same = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();
  let suggestions = $derived(
    known.filter((name) => !tags.some((tag) => same(tag, name))),
  );

  function add() {
    const name = text.trim();
    text = "";
    if (name === "" || tags.some((tag) => same(tag, name))) return;
    onchange([...tags, name]);
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key === "Enter" || event.key === ",") {
      event.preventDefault();
      add();
    }
  }
</script>

<div class="tag-input">
  <label for={id}>{label}</label>
  <ul aria-label={label}>
    {#each tags as tag (tag)}
      <li>
        {tag}
        <button
          aria-label="Remove {tag}"
          onclick={() => onchange(tags.filter((kept) => kept !== tag))}
        >
          ×
        </button>
      </li>
    {/each}
  </ul>
  <input
    {id}
    list="{id}-known"
    bind:value={text}
    {onkeydown}
    onblur={add}
    maxlength="40"
    autocomplete="off"
    data-autofocus
  />
  <datalist id="{id}-known">
    {#each suggestions as name (name)}
      <option value={name}></option>
    {/each}
  </datalist>
</div>

<style>
  .tag-input {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    margin: 8px 0;
  }

  ul {
    display: contents;
    list-style: none;
  }

  li {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    padding: 1px 2px 1px 10px;
    border: 1px solid color-mix(in srgb, var(--selected) 35%, transparent);
    border-radius: 999px;
    background: var(--selected-soft);
    font-size: 0.9rem;
    animation: pop 120ms var(--ease);
  }

  li button {
    border: none;
    border-radius: 999px;
    background: none;
    padding: 0 7px;
    line-height: 1.4;
  }

  li button:hover:not(:disabled) {
    background: color-mix(in srgb, var(--selected) 20%, transparent);
  }

  input {
    flex: 1;
    min-width: 140px;
  }
</style>
