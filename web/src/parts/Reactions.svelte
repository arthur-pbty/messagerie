<script lang="ts">
  import type { Reaction } from '../core/types.ts';
  import { text } from '../lib/messages.ts';

  let {
    reactions,
    friend,
    disabled,
    onreact,
  }: {
    reactions: Reaction[];
    friend: string;
    disabled: boolean;
    /** `null` pour retirer la sienne. */
    onreact: (emoji: string | null) => void;
  } = $props();

  const chips = $derived(
    [...new Set(reactions.map(({ emoji }) => emoji))].map((emoji) => {
      const by = reactions.filter((reaction) => reaction.emoji === emoji);
      const names = by.map(({ fromMe }) => (fromMe ? text.message.me : friend));
      return { emoji, count: by.length, mine: by.some(({ fromMe }) => fromMe), names };
    }),
  );
</script>

<p>
  {#each chips as { emoji, count, mine, names } (emoji)}
    <button
      type="button"
      class={{ mine }}
      aria-label={text.message.reaction(emoji, names)}
      {disabled}
      onclick={() => onreact(mine ? null : emoji)}
    >
      {emoji}{#if count > 1}<span>{count}</span>{/if}
    </button>
  {/each}
</p>

<style>
  p {
    display: flex;
    gap: 0.3rem;
    margin: 0.2rem 0 0;
  }

  button {
    display: flex;
    gap: 0.3rem;
    align-items: center;
    min-width: 2.4rem;
    min-height: 1.8rem;
    justify-content: center;
    padding: 0 0.5rem;
    border: 1.5px solid var(--line);
    border-radius: var(--corner);
    background: none;
    color: inherit;
    font: inherit;
    font-size: 1rem;
    line-height: 1.2;
    cursor: pointer;
  }

  /* Surlignée : c'est la mienne. */
  .mine {
    border-color: var(--on-marker);
    background: var(--marker);
    color: var(--on-marker);
  }

  button:disabled {
    cursor: default;
  }
</style>
