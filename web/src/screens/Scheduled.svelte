<script lang="ts">
  import { tick, untrack } from 'svelte';
  import type { Conversation, Draft, Message } from '../core/types.ts';
  import { momentOf } from '../lib/dates.ts';
  import { nameOf } from '../lib/friends.ts';
  import { messageFor, text } from '../lib/messages.ts';
  import { codeOf, type Session } from '../lib/session.svelte.ts';
  import Attachment from '../parts/Attachment.svelte';
  import Confirm from '../parts/Confirm.svelte';
  import Schedule from '../parts/Schedule.svelte';
  import Title from '../parts/Title.svelte';
  import Viewer from '../parts/Viewer.svelte';

  let { session, conversation }: { session: Session; conversation: Conversation } = $props();

  const id = $props.id();
  const words = text.schedule;
  const friends = $derived(conversation.status === 'friends');

  /** `undefined` tant que rien n'a été lu. */
  let messages = $state.raw<Message[]>();
  let failure = $state('');
  /** Ce qui vient d'arriver à un message. */
  let notice = $state('');
  let busy = $state(false);
  let editing = $state.raw<Message>();
  /** La photo ouverte en grand. */
  let opened = $state.raw<Message>();
  let list: HTMLElement;

  let readings = 0;

  async function load() {
    const reading = ++readings;
    const isLast = () => reading === readings;
    try {
      const listed = await session.scheduled(conversation.id);
      if (!isLast()) return;
      messages = listed;
      failure = '';
    } catch (error) {
      const here = await session.scheduledHere(conversation.id).catch(() => []);
      if (!isLast()) return;
      const known = new Set(here.map(({ id }) => id));
      const others = (messages ?? []).filter(({ id }) => !known.has(id));
      messages = [...others, ...here].sort((a, b) => a.at! - b.at!);
      failure = codeOf(error);
    }
  }

  $effect(() => {
    void [conversation.scheduled, session.online];
    void untrack(load);
  });
  $effect(() =>
    session.listen(({ reload }) => {
      if (reload.includes(conversation.id)) void load();
    }),
  );

  /** Ce que le serveur a accepté se voit tout de suite, sans attendre de relire. */
  async function settle(message: Message, told: string) {
    notice = told;
    messages = messages?.filter((one) => one !== message);
    void load();
    await tick();
    // Le bouton qui avait le clavier est parti avec le message.
    if (document.activeElement === document.body) list.focus({ preventScroll: true });
  }

  /** Il n'est plus dans la liste : parti, ou supprimé ailleurs. */
  async function gone(message: Message) {
    const found = await session.find(conversation.id, [message.id]).catch(() => []);
    await settle(message, found.length ? words.tooLate : words.removedElsewhere);
  }

  async function change(message: Message, written: string, at?: number): Promise<void> {
    const { file, replyTo } = message;
    const draft: Draft = {
      text: written,
      ...(file && { file }),
      ...(replyTo !== null && { replyTo }),
      ...(at !== undefined && { at }),
    };
    notice = '';
    try {
      await session.reschedule(conversation.id, message.id, draft);
    } catch (error) {
      if (codeOf(error) !== 'message_gone') throw error;
      await gone(message);
      return;
    }
    if (at === undefined) return settle(message, words.sent);
    notice = words.changed(momentOf(at, session.now));
    void load();
  }

  async function sendNow(message: Message) {
    if (busy) return;
    busy = true;
    failure = '';
    try {
      await change(message, message.text);
    } catch (error) {
      failure = codeOf(error);
    } finally {
      busy = false;
    }
  }

  async function remove(message: Message) {
    notice = '';
    try {
      await session.unschedule(conversation.id, message.id);
    } catch (error) {
      if (codeOf(error) !== 'message_gone') throw error;
      return gone(message);
    }
    await settle(message, words.removed);
  }

  function problem({ state }: Message): string {
    if (state === 'missed') return words.missed;
    if (state === 'refused') return words.refused;
    return state === 'lost' ? messageFor('file_gone', 'other') : '';
  }

  /** L'ID de l'élément qui montre son contenu. */
  const saidOf = (message: Message) => `${id}-${message.id}`;
  const capitalized = (moment: string) => moment[0]!.toUpperCase() + moment.slice(1);
</script>

<a href="#discussion/{conversation.id}">{text.back}</a>
<Title text={words.list} />
<p class="soft to">{words.to(nameOf(conversation))}</p>
<p role="status" class={{ notice }}>{notice}</p>
{#if failure}
  <p role="alert" class="error">{messageFor(failure, 'other')}</p>
  <button type="button" class="button small" onclick={load}>{words.retry}</button>
{/if}

<section aria-label={words.list} tabindex="-1" bind:this={list}>
  {#if messages?.length}
    <ul>
      {#each messages as message (message.id)}
        <li>
          <h2>{capitalized(momentOf(message.at!, session.now))}</h2>
          <div class={['text', { pictured: message.file }]} id={saidOf(message)}>
            {#if message.file}
              <Attachment
                message={{ ...message, key: message.id }}
                files={session.files}
                onopen={() => (opened = message)}
                oncancel={() => {}}
              />
            {/if}
            {#if message.text}<p dir="auto">{message.text}</p>{/if}
          </div>
          {#if problem(message)}<p class="error">{problem(message)}</p>
          {:else if message.state === 'pending'}<p class="soft">{words.pending}</p>{/if}
          <div class="choices">
            {#if friends && message.state !== 'lost'}
              <button
                type="button"
                class="button small"
                aria-describedby={saidOf(message)}
                onclick={() => (editing = message)}
              >
                {words.edit}
              </button>
              <button
                type="button"
                class="button small"
                aria-describedby={saidOf(message)}
                aria-disabled={busy}
                onclick={() => sendNow(message)}
              >
                {words.sendNow}
              </button>
            {/if}
            <Confirm
              {...words.remove}
              danger
              small
              describedby={saidOf(message)}
              onconfirm={() => remove(message)}
            />
          </div>
        </li>
      {/each}
    </ul>
  {:else if messages && !failure}
    <p>{words.empty}</p>
  {/if}
</section>

{#if editing}
  <Schedule
    message={editing}
    onconfirm={async (at, written) => {
      await change(editing!, written, at);
      return '';
    }}
    onclose={() => (editing = undefined)}
  />
{/if}

{#if opened?.file}
  <Viewer
    file={opened.file}
    caption={opened.text}
    files={session.files}
    onclose={() => (opened = undefined)}
  />
{/if}

<style>
  .to {
    margin: -0.75rem 0 1.25rem;
  }

  .notice {
    margin: 0 0 1.25rem;
    padding: 0.75rem 1rem;
    border-radius: var(--corner);
    background: var(--gum);
    font-weight: 600;
  }

  [role='status']:not(.notice) {
    margin: 0;
  }

  section {
    margin-top: 1.25rem;
  }

  section:focus {
    outline: none;
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    padding: 1rem 0 1.25rem;
    border-top: 1px solid var(--line);
  }

  h2 {
    font-variant-numeric: tabular-nums;
  }

  li p {
    margin: 0;
  }

  /* Le même trait que dans la discussion : pas encore parti. */
  .text {
    box-sizing: border-box;
    width: fit-content;
    max-width: 100%;
    margin: 0.5rem 0;
    padding: 0.4rem 0.75rem;
    border: 2px dashed var(--action);
    border-radius: var(--corner);
  }

  .text p {
    white-space: pre-wrap;
  }

  .pictured {
    padding: 0.3rem;
  }

  .pictured p {
    padding: 0.25rem 0.45rem 0.1rem;
  }

  .choices {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    margin-top: 0.75rem;
  }
</style>
