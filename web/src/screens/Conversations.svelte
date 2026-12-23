<script lang="ts">
  import { nameOf } from '../lib/friends.ts';
  import { text } from '../lib/messages.ts';
  import type { Session } from '../lib/session.svelte.ts';
  import Portrait from '../parts/Portrait.svelte';
  import Title from '../parts/Title.svelte';

  let { session }: { session: Session } = $props();
</script>

<header>
  <Title text={text.conversations.title} />
  <a href="#compte">{text.conversations.account}</a>
</header>
{#if session.conversations.length}
  <ul>
    {#each session.conversations as conversation (conversation.id)}
      <li>
        <a href="#discussion/{conversation.id}">
          <Portrait id={conversation.friend} />
          <strong>{nameOf(conversation)}</strong>
        </a>
      </li>
    {/each}
  </ul>
{:else}
  <p>{text.conversations.empty}</p>
{/if}
<p class="actions">
  <a class="button primary" href="#ajouter">{text.conversations.add}</a>
</p>

<style>
  header {
    display: flex;
    flex-wrap: wrap;
    gap: 0 1rem;
    align-items: baseline;
    justify-content: space-between;
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    border-bottom: 1px solid var(--line);
  }

  li a {
    display: flex;
    gap: 1rem;
    align-items: center;
    padding: 0.85rem 0;
    color: inherit;
    text-decoration: none;
  }

  li a:hover strong {
    text-decoration: underline;
  }

  strong {
    min-width: 0;
    font-size: 1.2rem;
  }
</style>
