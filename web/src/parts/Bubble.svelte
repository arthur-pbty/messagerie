<script lang="ts">
  import { timeOf } from '../lib/dates.ts';
  import { text } from '../lib/messages.ts';
  import type { Shown } from '../lib/thread.svelte.ts';

  let {
    message,
    author,
    last,
    ondiscard,
  }: {
    message: Shown;
    author: string;
    /** Le dernier d'une suite : lui seul porte l'heure. */
    last: boolean;
    ondiscard: () => void;
  } = $props();

  const notice = $derived(message.kind === 'text' ? '' : text.conversation[message.kind]);
</script>

<div class={['message', message.state, { mine: message.fromMe, last }]}>
  <span class="visually-hidden">{author} :</span>
  <p class={['text', { notice }]} dir="auto">{notice || message.text}</p>
  {#if message.state === 'refused'}
    <p class="under error">
      {text.conversation.refused}
      <button type="button" onclick={ondiscard}>{text.conversation.discard}</button>
    </p>
  {:else if last}
    {#if message.at === null}
      <p class="under late">
        {message.unsaved ? text.conversation.saving : text.conversation.waiting}
      </p>
    {:else}
      <p class="under">{timeOf(message.at)}</p>
    {/if}
  {/if}
</div>

<style>
  .message {
    display: flex;
    flex-direction: column;
    align-items: start;
    margin-bottom: 0.2rem;
  }

  .mine {
    align-items: end;
  }

  .last,
  .refused {
    margin-bottom: 0.9rem;
  }

  p {
    margin: 0;
  }

  .text {
    box-sizing: border-box;
    max-width: min(85%, 34rem);
    padding: 0.4rem 0.75rem;
    border: 2px solid transparent;
    border-radius: var(--corner);
    background: var(--gum) border-box;
    white-space: pre-wrap;
  }

  .mine .text {
    background: var(--lining) border-box;
    color: #ffffff;
  }

  .refused .text {
    border-color: var(--red);
    background: none;
    color: inherit;
  }

  /* Un envoi normal est trop court pour changer d'aspect deux fois. */
  .pending .text {
    animation: waiting 0s 1s forwards;
  }

  @keyframes waiting {
    to {
      border: 2px dashed var(--action);
      background: none;
      color: inherit;
    }
  }

  .text.notice {
    border: 2px solid var(--line);
    background: none;
    color: var(--ink-soft);
  }

  .under {
    margin-top: 0.15rem;
    color: var(--ink-soft);
    font-size: 0.9rem;
    font-variant-numeric: tabular-nums;
  }

  .under.error {
    color: var(--red);
  }

  button {
    padding: 0.25rem;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    text-decoration: underline;
    cursor: pointer;
  }
</style>
