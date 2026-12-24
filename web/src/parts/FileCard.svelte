<script lang="ts">
  import { untrack } from 'svelte';
  import type { Attachment } from '../core/types.ts';
  import { Shelved, type Files } from '../lib/files.svelte.ts';
  import { downloadFailure, percent, sizeOf, text } from '../lib/messages.ts';
  import type { Outgoing } from '../lib/outbox.svelte.ts';
  import Transfer from './Transfer.svelte';

  /** Un fichier à enregistrer. */
  let {
    file,
    files,
    outgoing,
    oncancel,
  }: {
    file: Attachment;
    files: Files;
    /** Encore en train de partir. */
    outgoing: Outgoing | undefined;
    oncancel: () => void;
  } = $props();

  const shelved = untrack(() => new Shelved(files, file));
  $effect(() => shelved.cancel);
  const told = $derived(shelved.progress === null ? sizeOf(file.size) : percent(shelved.progress));
</script>

<div class="card">
  <svg viewBox="0 0 24 28" aria-hidden="true"><path d="M3 2h12l6 6v18H3zM15 2v6h6" /></svg>
  {#if outgoing}
    <span class="about">
      <span class="name" dir="auto">{file.name}</span>
      <span class="size">
        {#if outgoing.failure}{sizeOf(file.size)}
        {:else}<Transfer progress={outgoing.progress} {oncancel} />{/if}
      </span>
    </span>
  {:else}
    <!-- Reste en place pendant le téléchargement, pour garder le clavier. -->
    <button
      type="button"
      class="about"
      aria-label={text.file.saveNamed(file.name, told)}
      aria-disabled={shelved.progress !== null}
      onclick={shelved.save}
    >
      <span class="name" dir="auto">{file.name}</span>
      <span class="size" aria-live="off">{told}</span>
    </button>
    {#if shelved.progress !== null}
      <button type="button" class="cancel" onclick={shelved.cancel}>{text.file.cancel}</button>
    {/if}
  {/if}
</div>
{#if shelved.failure}<p>{downloadFailure(shelved.failure)}</p>{/if}

<style>
  .card {
    display: flex;
    gap: 0.75rem;
    align-items: center;
    max-width: 100%;
    padding: 0.2rem 0;
  }

  svg {
    flex: none;
    width: 1.6rem;
    fill: none;
    stroke: currentcolor;
    stroke-width: 1.8;
    stroke-linejoin: round;
  }

  .about {
    display: grid;
    min-width: 0;
    text-align: left;
  }

  button {
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }

  .about:hover .name,
  .cancel {
    text-decoration: underline;
  }

  .cancel {
    align-self: end;
    padding: 0.25rem;
  }

  .name {
    font-weight: 650;
    line-height: 1.3;
  }

  .size {
    display: flex;
    align-items: center;
    /* La même hauteur, avec ou sans « Annuler ». */
    min-height: 2rem;
    font-size: 0.95rem;
    font-variant-numeric: tabular-nums;
  }

  p {
    margin: 0 0 0.3rem;
    font-weight: 600;
  }
</style>
