<script lang="ts">
  import { tick, untrack } from 'svelte';
  import type { Conversation, Message } from '../core/types.ts';
  import { dayOf } from '../lib/dates.ts';
  import { isAmbiguous, nameOf } from '../lib/friends.ts';
  import { messageFor, text } from '../lib/messages.ts';
  import type { Session } from '../lib/session.svelte.ts';
  import { Thread } from '../lib/thread.svelte.ts';
  import Bubble from '../parts/Bubble.svelte';
  import Composer from '../parts/Composer.svelte';
  import Title from '../parts/Title.svelte';

  let { session, conversation }: { session: Session; conversation: Conversation } = $props();

  /** Deux messages aussi proches n'ont qu'une heure pour deux. */
  const TOGETHER_SECONDS = 5 * 60;
  /** Plus haut que cela, la personne relit : rien ne doit bouger. */
  const NEAR_PIXELS = 80;

  const name = $derived(nameOf(conversation));
  const { id } = untrack(() => conversation);
  const thread = untrack(() => new Thread(session, id));
  void thread.load();
  $effect(() => session.listen((news) => thread.heard(news)));

  // Une lecture ratée faute de réseau reprend avec lui.
  $effect(() => {
    if (session.online) untrack(() => thread.failure && void thread.load());
  });

  let visible = $state(document.visibilityState === 'visible');
  $effect(() => {
    if (visible && session.online && conversation.unread) void session.markRead(id);
  });

  const at = (message: Message) => message.at ?? session.now;
  const day = (message: Message) => dayOf(at(message), session.now);
  const together = (one: Message, next: Message | undefined) =>
    next !== undefined &&
    one.fromMe === next.fromMe &&
    one.state === next.state &&
    day(one) === day(next) &&
    at(next) - at(one) < TOGETHER_SECONDS;
  const rows = $derived(
    thread.messages.map((message, index, all) => {
      const previous = all[index - 1];
      return {
        message,
        day: previous && day(previous) === day(message) ? '' : day(message),
        last: !together(message, all[index + 1]),
      };
    }),
  );

  let scroller: HTMLElement;
  let away = $state(false);
  let arrived = $state(false);
  let latest: string | undefined;

  // Le bas de la discussion est le point fixe : un message de plus décalerait
  // ce que la personne est en train de relire.
  $effect.pre(() => {
    const newest = thread.messages.at(-1)?.key;
    if (newest === latest) return;
    latest = newest;
    if (!untrack(() => away)) return;
    const before = scroller.scrollHeight;
    void tick().then(() => {
      scroller.scrollTop -= scroller.scrollHeight - before;
      arrived = true;
    });
  });

  function scrolled() {
    away = scroller.scrollTop < -NEAR_PIXELS;
    if (!away) arrived = false;
  }

  function toBottom() {
    scroller.scrollTop = 0;
    scrolled();
  }

  function send(written: string) {
    toBottom();
    return thread.send(written);
  }

  async function older() {
    await thread.older();
    // Le bouton a disparu : le clavier repart de la discussion.
    if (!thread.more) scroller.focus({ preventScroll: true });
  }
</script>

<svelte:document onvisibilitychange={() => (visible = document.visibilityState === 'visible')} />

<div class="conversation">
  <header>
    <a class="back" href="#accueil">{text.back}</a>
    <div>
      <Title text={name} tab="" />
      {#if !session.online}
        <p class="soft late">{text.offline}</p>
      {:else if isAmbiguous(conversation, session.conversations)}
        <p class="soft">{conversation.friend}</p>
      {/if}
    </div>
    <a href="#discussion/{id}/fiche">{text.conversation.card}</a>
  </header>

  <div class="reading">
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div
      class="scroll"
      role="log"
      aria-label={text.conversation.messages}
      aria-live={thread.loading ? 'off' : 'polite'}
      tabindex="0"
      onscroll={scrolled}
      bind:this={scroller}
    >
      <div>
        {#if thread.failure}
          <p role="alert" class="error">{messageFor(thread.failure, 'other')}</p>
          <button type="button" class="button small" onclick={() => thread.load()}>
            {text.conversation.retry}
          </button>
        {:else if thread.more}
          <button
            type="button"
            class="button small older"
            aria-disabled={thread.loading}
            onclick={older}
          >
            {text.conversation.older}
          </button>
        {:else if !thread.loading && !rows.length && conversation.status === 'friends'}
          <p class="empty">{text.conversation.empty}</p>
        {/if}
        {#each rows as { message, day, last } (message.key)}
          {#if day}<h2>{day}</h2>{/if}
          <Bubble
            {message}
            {last}
            author={message.fromMe ? text.conversation.me : name}
            ondiscard={() => void thread.discard(message)}
          />
        {/each}
      </div>
    </div>
    {#if away}
      <button type="button" class={['button small down', { primary: arrived }]} onclick={toBottom}>
        {arrived ? text.conversation.arrived : text.conversation.down}
      </button>
    {/if}
  </div>

  <footer>
    {#if conversation.status === 'friends'}
      <Composer {session} {id} {send} />
    {:else}
      <p>{text.conversation[conversation.status]}</p>
    {/if}
  </footer>
</div>

<style>
  .conversation {
    /* Les lignes vont d'un bord à l'autre, le texte reste au milieu. */
    --side: max(1.25rem, (100% - 46rem) / 2);
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
  }

  header {
    display: flex;
    gap: 1rem;
    align-items: baseline;
    justify-content: space-between;
    padding: 0.5rem var(--side) 0.75rem;
  }

  header div {
    flex: 1;
    min-width: 0;
  }

  header :global(h1) {
    margin: 0;
    font-size: 1.35rem;
    line-height: 1.25;
  }

  header p {
    margin: 0;
  }

  .reading {
    display: flex;
    position: relative;
    flex: 1;
    min-height: 0;
    border-block: 1px solid var(--line);
  }

  /* Dans ce sens, le navigateur tient lui-même le bas de la discussion : à
     l'ouverture, et quand le clavier du téléphone réduit l'écran. */
  .scroll {
    display: flex;
    flex: 1;
    flex-direction: column-reverse;
    min-width: 0;
    padding: 1rem var(--side) 0;
    overflow-y: auto;
    overflow-anchor: none;
    overscroll-behavior: contain;
  }

  .scroll:focus-visible {
    outline-offset: -3px;
  }

  h2 {
    margin: 1.25rem 0 0.75rem;
    color: var(--ink-soft);
    font-size: 1rem;
    font-weight: 650;
    text-align: center;
  }

  .older {
    display: block;
    margin: 0 auto;
  }

  .empty {
    margin: 0 0 1rem;
  }

  .down {
    position: absolute;
    bottom: 0.75rem;
    left: 50%;
    background: var(--paper);
    transform: translateX(-50%);
  }

  .down.primary {
    background: var(--action);
  }

  footer {
    padding: 0.75rem var(--side);
  }

  footer p {
    margin: 0;
  }

  @media (min-width: 50rem) {
    .back {
      display: none;
    }
  }
</style>
