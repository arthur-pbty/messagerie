<script lang="ts">
  import { durationOf } from '../lib/messages.ts';

  /** Choisir un temps, ou aucun. */
  let {
    label,
    hint,
    none,
    choices,
    value = $bindable(),
  }: {
    label: string;
    hint: string;
    /** Le choix sans limite de temps. */
    none: string;
    /** En secondes. */
    choices: number[];
    value: number | null;
  } = $props();

  const id = $props.id();
  /** Une autre app a pu en choisir une autre. */
  const all = $derived(value === null || choices.includes(value) ? choices : [value, ...choices]);
</script>

<label for={id}>{label}</label>
<p id="{id}-hint" class="soft">{hint}</p>
<select {id} aria-describedby="{id}-hint" bind:value>
  <option value={null}>{none}</option>
  {#each all as choice (choice)}<option value={choice}>{durationOf(choice)}</option>{/each}
</select>

<style>
  label {
    font-weight: 650;
  }

  p {
    margin: 0.15rem 0 0.5rem;
  }

  select {
    min-height: 3.05rem;
    margin: 0 0.6rem 0.6rem 0;
    padding: 0 0.85rem;
    border: 1.5px solid var(--ink-soft);
    border-radius: var(--corner);
    background: var(--paper);
    color: inherit;
    font: inherit;
  }
</style>
