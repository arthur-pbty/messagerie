<script lang="ts">
  import type { Call } from '../lib/call.svelte.ts';
  import { text } from '../lib/messages.ts';
  import CallIcon from './CallIcon.svelte';

  /** L'appel, réduit à une ligne pendant qu'on fait autre chose. */
  let {
    call,
    name,
    told,
    onopen,
    onclose,
  }: {
    call: Call;
    name: string;
    /** La durée, ou ce qui se passe. */
    told: string;
    onopen: () => void;
    /** L'appel est fini. */
    onclose: () => void;
  } = $props();
</script>

<section aria-label={text.call.with(name)}>
  <p><strong>{name}</strong> <span>{told}</span></p>
  {#if call.stage === 'over'}
    <button type="button" class="button small" onclick={onclose}>{text.call.close}</button>
  {:else}
    <button type="button" class="button small" onclick={onopen}>{text.call.open}</button>
    <button type="button" class="hang-up" aria-label={text.call.hangUp} onclick={() => call.hangUp()}>
      <CallIcon name="hangUp" />
    </button>
  {/if}
</section>

<style>
  section {
    display: flex;
    position: sticky;
    z-index: 5;
    top: 0;
    flex: none;
    gap: 0.6rem;
    align-items: center;
    padding: 0.5rem 1.25rem;
    border-bottom: 2px solid var(--action);
    background: var(--gum);
  }

  p {
    display: flex;
    flex: 1;
    flex-wrap: wrap;
    gap: 0 0.6rem;
    min-width: 0;
    margin: 0;
    line-height: 1.3;
  }

  span {
    font-variant-numeric: tabular-nums;
  }

  .hang-up {
    display: grid;
    flex: none;
    place-items: center;
    width: 2.75rem;
    height: 2.75rem;
    padding: 0;
    border: 0;
    border-radius: var(--corner);
    background: var(--red);
    color: var(--paper);
    cursor: pointer;
  }
</style>
