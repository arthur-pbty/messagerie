<script lang="ts">
  import { tick, untrack } from 'svelte';
  import type { Conversation, Message } from '../core/types.ts';
  import { filesOf } from '../lib/chosen.svelte.ts';
  import { dayOf } from '../lib/dates.ts';
  import { isAmbiguous, nameOf } from '../lib/friends.ts';
  import { durationOf, messageFor, text } from '../lib/messages.ts';
  import { codeOf, type Session } from '../lib/session.svelte.ts';
  import { Thread, type Shown } from '../lib/thread.svelte.ts';
  import Actions from '../parts/Actions.svelte';
  import Bubble from '../parts/Bubble.svelte';
  import CallIcon from '../parts/CallIcon.svelte';
  import Composer from '../parts/Composer.svelte';
  import Title from '../parts/Title.svelte';
  import Viewer from '../parts/Viewer.svelte';

  let { session, conversation }: { session: Session; conversation: Conversation } = $props();

  /** Deux messages aussi proches n'ont qu'une heure pour deux. */
  const TOGETHER_SECONDS = 5 * 60;
  /** Plus haut que cela, la personne relit : rien ne doit bouger. */
  const NEAR_PIXELS = 80;

  const name = $derived(nameOf(conversation));
  const friends = $derived(conversation.status === 'friends');
  const { id } = untrack(() => conversation);
  const thread = untrack(() => new Thread(session, id));
  thread.replyTo(untrack(() => session.drafts.get(id)?.replyTo ?? null));
  void thread.load();
  $effect(() => session.listen((news) => thread.heard(news)));
  $effect(() => session.outbox.listen(id, (key, message) => thread.sent(key, message)));

  // Une lecture ratée faute de réseau reprend avec lui.
  $effect(() => {
    if (session.online) untrack(() => thread.failure && void thread.load());
  });

  let visible = $state(document.visibilityState === 'visible');
  $effect(() => {
    const shown = visible && !session.calls.covers;
    if (shown && session.online && conversation.unread) void session.markRead(id);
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

  /** Le dernier de nos messages que l'ami a lu. */
  const read = $derived.by(() => {
    const { friendRead } = conversation;
    if (friendRead === null) return undefined;
    const seen = ({ fromMe, seq }: Shown) => fromMe && seq !== null && seq <= friendRead;
    return thread.messages.findLast(seen)?.key;
  });
  const typing = $derived(friends && session.typing.friends.has(id));

  let scroller: HTMLElement;
  let away = $state(false);
  let arrived = $state(false);
  let latest: string | undefined;

  // Le bas de la discussion est le point fixe : un message de plus décalerait
  // ce que la personne est en train de relire.
  $effect.pre(() => {
    // Un message reçu passe avant ceux qui sont en train de partir.
    const settled = thread.messages.findLast(({ outgoing }) => !outgoing)?.key;
    const newest = `${settled} ${thread.messages.at(-1)?.key}`;
    if (newest === latest) return;
    latest = newest;
    if (!untrack(() => away)) return;
    const before = scroller.scrollHeight;
    void tick().then(() => {
      scroller.scrollTop -= scroller.scrollHeight - before;
      arrived = true;
    });
  });

  /** Plus haut dans la discussion, le dernier message visible. */
  let lowest = $state<string>();

  function scrolled() {
    away = scroller.scrollTop < -NEAR_PIXELS;
    if (!away) arrived = false;
    const { bottom } = scroller.getBoundingClientRect();
    const visible = (button: Element) => button.getBoundingClientRect().bottom <= bottom;
    lowest = away ? buttons().findLast(visible)?.dataset.key : undefined;
  }

  function toBottom() {
    scroller.scrollTop = 0;
    scrolled();
  }

  let composer = $state<Composer>();
  /** Le message dont le menu est ouvert, et ce qui l'a ouvert. */
  let chosen = $state.raw<{ id: string; anchor: Element; close: () => void }>();
  const target = $derived(thread.messages.find((message) => message.id === chosen?.id));
  let failure = $state('');

  function openMenu(id: string, anchor: Element) {
    // La fermeture d'un menu s'annonce après coup : le suivant est peut-être déjà là.
    const close = () => {
      if (chosen === menu) chosen = undefined;
    };
    const menu = { id, anchor, close };
    chosen = menu;
  }

  /** La photo ouverte en grand. */
  let opened = $state<string>();
  const viewed = $derived(thread.messages.find(({ key }) => key === opened));

  function cancel({ outgoing }: Shown) {
    session.outbox.cancel(outgoing!);
    // Ce qui était écrit avec le fichier n'est pas perdu.
    composer?.giveBack(outgoing!.post.text);
  }

  let dropping = $state(false);

  function dragged(event: DragEvent) {
    if (!friends || !event.dataTransfer?.types.includes('Files')) return;
    event.preventDefault();
    dropping = true;
  }

  function dropped(event: DragEvent) {
    if (!dropping) return;
    event.preventDefault();
    dropping = false;
    composer?.choose(filesOf(event.dataTransfer));
  }

  /** Ce changement est déjà à l'écran. S'il échoue, il se défait. */
  function attempt(change: Promise<void>) {
    failure = '';
    change.catch((error) => (failure = messageFor(codeOf(error), 'other')));
  }

  async function deleteForMe(message: Message) {
    await thread.deleteForMe(message);
    void tick().then(() => {
      // Le bouton qui avait le clavier est parti avec le message.
      if (document.activeElement === document.body) scroller.focus({ preventScroll: true });
    });
  }

  /** Le clavier ne s'arrête qu'une fois dans la discussion : ici, ou au dernier message. */
  let current = $state<string>();
  const sent = $derived(thread.messages.filter(({ seq }) => seq !== null));
  const stop = $derived((sent.find(({ key }) => key === (current ?? lowest)) ?? sent.at(-1))?.key);
  const buttons = () => [...scroller.querySelectorAll<HTMLElement>('.more')];

  function moved(event: KeyboardEvent) {
    const step = { ArrowUp: -1, ArrowDown: 1 }[event.key];
    const from = event.target as Element;
    if (!step || !from.matches('.more')) return;
    event.preventDefault();
    const all = buttons();
    all[all.indexOf(from as HTMLElement) + step]?.focus();
  }

  const canCall = 'mediaDevices' in navigator && 'RTCPeerConnection' in window;
  const call = (video: boolean) => void session.calls.start(id, video);

  let reached = $state<string>();

  async function follow(quoted: string) {
    if (!(await thread.reach(quoted))) return;
    reached = undefined;
    await tick();
    const found = scroller.querySelector<HTMLElement>(`[data-id="${CSS.escape(quoted)}"]`);
    found?.scrollIntoView({ block: 'center' });
    found?.focus({ preventScroll: true });
    reached = quoted;
  }

  async function older() {
    await thread.older();
    // Le bouton a disparu : le clavier repart de la discussion.
    if (!thread.more) scroller.focus({ preventScroll: true });
  }
</script>

<svelte:document onvisibilitychange={() => (visible = document.visibilityState === 'visible')} />
<!-- Partout : à côté, le navigateur ouvrirait le fichier à la place de l'app. -->
<svelte:window
  ondragenter={dragged}
  ondragover={dragged}
  ondragleave={({ relatedTarget }) => (dropping = relatedTarget !== null && dropping)}
  ondrop={dropped}
/>

<div class="conversation">
  <header>
    <a class="back" href="#accueil">{text.back}</a>
    <div>
      <Title text={name} tab="" />
      {#if !session.online}
        <p class="soft late">{text.offline}</p>
      {:else if typing}
        <p class="soft typing">{text.conversation.typing}</p>
      {:else if isAmbiguous(conversation, session.conversations)}
        <p class="soft">{conversation.friend}</p>
      {/if}
    </div>
    {#if friends && canCall}
      <div class="calls">
        {#each ['audio', 'video'] as const as kind (kind)}
          <button
            type="button"
            aria-label={text.call[kind]}
            title={text.call[kind]}
            disabled={session.calls.active !== null}
            onclick={() => call(kind === 'video')}
          >
            <CallIcon name={kind} />
          </button>
        {/each}
      </div>
    {/if}
    <a href="#discussion/{id}/fiche">{text.conversation.card}</a>
  </header>

  <div class="reading">
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
    <div
      class="scroll"
      role="log"
      aria-label={text.conversation.messages}
      aria-live={thread.loading ? 'off' : 'polite'}
      tabindex="0"
      onscroll={scrolled}
      onkeydown={moved}
      onfocusout={() => (current = undefined)}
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
            files={session.files}
            online={session.online}
            {last}
            read={message.key === read}
            {friends}
            quoted={message.replyTo === null ? null : thread.quoted(message.replyTo)}
            friend={name}
            stop={message.key === stop}
            reached={message.id === reached}
            onactions={(anchor) => openMenu(message.id, anchor)}
            onfollow={() => void follow(message.replyTo!)}
            onreact={(emoji) => attempt(thread.react(message, emoji))}
            ondiscard={() => void thread.discard(message)}
            onopen={() => (opened = message.key)}
            oncancel={() => cancel(message)}
            onretry={() => session.outbox.retry(message.outgoing!)}
            onreached={() => (reached = undefined)}
            onfocus={() => (current = message.key)}
            oncall={call}
            now={session.now}
          />
        {/each}
      </div>
    </div>
    {#if away}
      <button type="button" class={['button small down', { primary: arrived }]} onclick={toBottom}>
        {arrived ? text.conversation.arrived : text.conversation.down}
      </button>
    {/if}
    {#if dropping}<p class="drop">{text.conversation.drop}</p>{/if}
  </div>

  <footer>
    {#if failure}<p role="alert" class="error">{failure}</p>{/if}
    <p role="status" class={{ planned: conversation.scheduled }}>
      {#if conversation.scheduled}
        <a href="#discussion/{id}/programmes">{text.schedule.count(conversation.scheduled)}</a>
      {/if}
    </p>
    {#if friends && conversation.lasts !== null}
      <p class="soft">{text.conversation.vanishing(durationOf(conversation.lasts))}</p>
    {/if}
    {#if conversation.status === 'friends'}
      <Composer {session} {id} {thread} friend={name} tellsPresence={conversation.friendRead !== null} onsend={toBottom} bind:this={composer} />
    {:else}
      <p>{text.conversation[conversation.status]}</p>
    {/if}
  </footer>
</div>

{#if target && chosen}
  {#key chosen}
    <Actions
      message={target}
      anchor={chosen.anchor}
      {name}
      {friends}
      onreact={(emoji) => attempt(thread.react(target, emoji))}
      onreply={() => composer?.reply(target)}
      onedit={() => void composer?.edit(target)}
      ondeleteforall={() => attempt(thread.deleteForAll(target))}
      ondeleteforme={() => deleteForMe(target)}
      onclose={untrack(() => chosen!.close)}
    />
  {/key}
{/if}

{#if viewed?.file}
  <Viewer
    file={viewed.file}
    caption={viewed.text}
    files={session.files}
    onclose={() => (opened = undefined)}
  />
{/if}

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

  header > div:not(.calls) {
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

  .calls {
    display: flex;
    align-self: center;
  }

  .calls button {
    display: grid;
    place-items: center;
    width: 2.75rem;
    height: 2.75rem;
    margin-block: -0.5rem;
    padding: 0;
    border: 0;
    border-radius: var(--corner);
    background: none;
    color: var(--action);
    cursor: pointer;
  }

  .calls button:hover:enabled {
    background: var(--gum);
  }

  .calls button:disabled {
    opacity: 0.45;
    cursor: default;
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

  .drop {
    display: grid;
    position: absolute;
    inset: 0.75rem;
    place-items: center;
    margin: 0;
    border: 3px dashed var(--action);
    border-radius: var(--corner);
    background: var(--paper);
    color: var(--action);
    font-size: 1.2rem;
    font-weight: 700;
    /* Le fichier est déposé sur l'app entière. */
    pointer-events: none;
  }

  footer {
    padding: 0.75rem var(--side);
  }

  footer p {
    margin: 0;
  }

  footer .error,
  .planned {
    margin-bottom: 0.6rem;
  }

  @media (min-width: 50rem) {
    .back {
      display: none;
    }
  }
</style>
