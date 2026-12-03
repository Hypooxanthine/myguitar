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
    padding: 0 0 0 8px;
    border: 1px solid var(--border);
    border-radius: 12px;
  }

  li button {
    border: none;
    background: none;
    padding: 0 6px;
  }
</style>
