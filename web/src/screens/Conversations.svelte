<script lang="ts">
  import type { Message } from '../core/types.ts';
  import { shortDate } from '../lib/dates.ts';
  import { isAmbiguous, nameOf } from '../lib/friends.ts';
  import { summary, text } from '../lib/messages.ts';
  import type { Session } from '../lib/session.svelte.ts';
  import Notifications from '../parts/Notifications.svelte';
  import Portrait from '../parts/Portrait.svelte';
  import Title from '../parts/Title.svelte';

  /** `open` : l'ID de la discussion ouverte à côté. */
  let { session, open }: { session: Session; open?: string | undefined } = $props();

  /** Un fichier n'est pas parti : la discussion dit lequel. */
  function isStuck(id: string): boolean {
    const { items, lost } = session.outbox;
    return (
      items.some((one) => one.conversation === id && one.failure) ||
      lost.some((one) => one.conversation === id)
    );
  }

  /** Une seule fois, quand il y a quelqu'un pour écrire. */
  const offered = $derived(
    session.conversations.length > 0 &&
      !session.notify.answered &&
      (session.notify.state === 'off' || session.notify.state === 'install'),
  );

  function preview(message: Message): string {
    const { state, kind, fromMe } = message;
    if (state === 'refused' || state === 'lost') return text.conversations.refused;
    const mine = fromMe && (kind === 'text' || kind === 'file');
    return mine ? `${text.conversation.me} : ${summary(message)}` : summary(message);
  }
</script>

<header>
  {#if open}<h2>{text.conversations.title}</h2>
  {:else}<Title text={text.conversations.title} tab="" />{/if}
  <a href="#compte">{text.conversations.account}</a>
</header>
{#if !session.online && !open}<p class="soft late">{text.offline}</p>{/if}
{#if offered}
  <section class="offer" aria-label={text.notify.title}>
    <Notifications notify={session.notify} offer />
  </section>
{/if}
{#if session.conversations.length}
  <ul>
    {#each session.conversations as conversation (conversation.id)}
      <li>
        <a
          href="#discussion/{conversation.id}"
          class={{ unread: conversation.unread }}
          aria-current={conversation.id === open ? 'page' : undefined}
        >
          <Portrait id={conversation.friend} />
          <span class="who">
            <strong>{nameOf(conversation)}</strong>
            {#if isAmbiguous(conversation, session.conversations)}
              <span class="soft">{conversation.friend}</span>
            {/if}
            {#if isStuck(conversation.id)}
              <span class="preview">{text.conversations.refused}</span>
            {:else if session.typing.friends.has(conversation.id)}
              <span class="preview">{text.conversation.typing}</span>
            {:else if conversation.last}
              <span class="preview">{preview(conversation.last)}</span>
            {/if}
          </span>
          <span class="when">
            {#if conversation.last?.at}
              <span>{shortDate(conversation.last.at, session.now)}</span>
            {/if}
            {#if conversation.unread}
              <mark>
                <span aria-hidden="true">{conversation.unread}</span>
                <span class="visually-hidden">
                  {text.conversations.unread(conversation.unread)}
                </span>
              </mark>
            {/if}
          </span>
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

  /* À côté d'une discussion, le titre garde la même taille, ouverte ou non. */
  @media (min-width: 50rem) {
    header :global(h1),
    h2 {
      margin: 0 0 0.5rem;
      font-size: 1.35rem;
      line-height: 1.25;
    }
  }

  header + p {
    margin: 0 0 0.5rem;
  }

  .offer {
    margin: 0 0 1rem;
    padding: 0.85rem 1rem 1rem;
    border-radius: var(--corner);
    background: var(--gum);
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

  li a:hover strong,
  [aria-current] strong {
    text-decoration: underline;
    text-decoration-thickness: 2px;
    text-underline-offset: 0.2em;
  }

  .who {
    display: grid;
    flex: 1;
    min-width: 0;
  }

  strong {
    font-size: 1.2rem;
    line-height: 1.3;
  }

  .preview {
    overflow: hidden;
    color: var(--ink-soft);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .unread .preview {
    color: inherit;
    font-weight: 650;
  }

  .when {
    display: grid;
    flex: none;
    gap: 0.25rem;
    justify-items: end;
    color: var(--ink-soft);
    font-size: 0.9rem;
    font-variant-numeric: tabular-nums;
  }

  mark {
    position: relative;
    min-width: 1.1em;
    padding: 0.05em 0.4em;
    background: var(--marker);
    color: var(--on-marker);
    font-size: 1rem;
    font-weight: 700;
    text-align: center;
  }
</style>
