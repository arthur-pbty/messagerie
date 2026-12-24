<script lang="ts">
  import type { Attachment as Attach } from 'svelte/attachments';
  import { percent, text } from '../lib/messages.ts';

  /** Un transfert en cours. `progress` va de 0 à 1. */
  let {
    progress,
    oncancel,
    focus = () => {},
  }: { progress: number; oncancel: () => void; focus?: Attach<HTMLElement> } = $props();
</script>

<span class="transfer" aria-live="off">
  <span role="progressbar" aria-label={text.file.progress} aria-valuenow={Math.floor(progress * 100)}>
    {percent(progress)}
  </span>
  <button type="button" onclick={oncancel} {@attach focus}>{text.file.cancel}</button>
</span>

<style>
  .transfer {
    display: inline-flex;
    flex-wrap: wrap;
    gap: 0 0.75rem;
    align-items: center;
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }

  [role='progressbar'] {
    min-width: 3em;
  }

  button {
    min-height: 2rem;
    padding: 0.25rem;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    text-decoration: underline;
    cursor: pointer;
  }
</style>
