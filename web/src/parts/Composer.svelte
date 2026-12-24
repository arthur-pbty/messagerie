<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { messageFor, text } from '../lib/messages.ts';
  import { codeOf, type Session } from '../lib/session.svelte.ts';
  import type { Shown, Thread } from '../lib/thread.svelte.ts';
  import Quote from './Quote.svelte';

  let {
    session,
    id,
    thread,
    friend,
    onsend,
  }: {
    session: Session;
    id: string;
    thread: Thread;
    /** Le nom de l'ami. */
    friend: string;
    onsend: () => void;
  } = $props();

  /** Le clavier d'un téléphone n'a pas de Maj+Entrée, et cache la moitié de l'écran. */
  const touch = matchMedia('(pointer: coarse)').matches;

  let draft = $state(untrack(() => session.drafts.get(id)?.text ?? ''));
  let editing = $state.raw<Shown | null>(null);
  /** Ce qui était en cours d'écriture avant de modifier un message. */
  let aside = '';
  let failure = $state('');
  let field: HTMLTextAreaElement;

  const { replyingTo } = $derived(thread);
  const quoted = $derived(replyingTo === null ? null : thread.quoted(replyingTo));

  $effect(() => {
    // Une modification abandonnée ne remplace pas ce qui était commencé.
    if (editing) return;
    session.drafts.set(id, { text: draft, ...(replyingTo !== null && { replyTo: replyingTo }) });
  });

  const focus = (field: HTMLElement) => {
    if (!touch) field.focus({ preventScroll: true });
  };

  export function reply(message: Shown): void {
    stopEditing();
    thread.replyTo(message.id);
    field.focus({ preventScroll: true });
  }

  export async function edit(message: Shown): Promise<void> {
    startEditing(message, message.text);
    field.focus({ preventScroll: true });
    await tick();
    field.setSelectionRange(draft.length, draft.length);
  }

  function startEditing(message: Shown, written: string) {
    if (!editing) aside = draft;
    editing = message;
    draft = written;
    failure = '';
  }

  function stopEditing() {
    if (!editing) return;
    editing = null;
    draft = aside;
    failure = '';
  }

  function stop() {
    if (editing) stopEditing();
    else thread.replyTo(null);
    field.focus({ preventScroll: true });
  }

  async function submit(event: Event) {
    event.preventDefault();
    if (!draft.trim()) return;
    failure = '';
    if (editing) await saveEdit(editing, draft);
    else await send(draft);
  }

  async function saveEdit(message: Shown, written: string) {
    stopEditing();
    if (written.trim() === message.text) return;
    try {
      await thread.edit(message, written);
    } catch (error) {
      startEditing(message, written);
      failure = messageFor(codeOf(error), 'other');
    }
  }

  async function send(written: string) {
    const replyTo = replyingTo;
    draft = '';
    thread.replyTo(null);
    onsend();
    try {
      await thread.send({ text: written, ...(replyTo !== null && { replyTo }) });
    } catch (error) {
      draft = draft ? `${written}\n${draft}` : written;
      thread.replyTo(replyingTo ?? replyTo);
      failure = messageFor(codeOf(error), 'other');
    }
  }

  function onkeydown(event: KeyboardEvent) {
    // Pendant la saisie d'un caractère composé, Entrée le valide.
    if (event.isComposing) return;
    if (event.key === 'Enter' && !event.shiftKey && !touch) void submit(event);
    if (event.key === 'Escape') stop();
  }
</script>

<form onsubmit={submit}>
  {#if failure}<p role="alert" class="error">{failure}</p>{/if}
  {#if editing || replyingTo !== null}
    <div class="about">
      <div>
        <p>
          {#if editing}{text.conversation.editing}
          {:else if quoted?.fromMe}{text.conversation.replyingToMe}
          {:else}{text.conversation.replying(friend)}{/if}
        </p>
        {#if !editing}<Quote message={quoted} author="" />{/if}
      </div>
      <button
        type="button"
        aria-label={editing ? text.conversation.stopEditing : text.conversation.stopReplying}
        onclick={stop}
      >
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="m3.5 3.5 9 9m0-9-9 9" /></svg>
      </button>
    </div>
  {/if}
  <textarea
    rows={Math.min(6, draft.split('\n').length)}
    aria-label={text.conversation.write}
    placeholder={text.conversation.write}
    bind:value={draft}
    bind:this={field}
    {onkeydown}
    {@attach focus}
  ></textarea>
  <!-- Sans cela, toucher le bouton refermerait le clavier. -->
  <button class="button primary" onpointerdown={(event) => event.preventDefault()}>
    {editing ? text.conversation.save : text.conversation.send}
  </button>
</form>

<style>
  form {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 0.6rem;
    align-items: end;
  }

  p {
    grid-column: 1 / -1;
    margin: 0;
  }

  .about {
    display: flex;
    grid-column: 1 / -1;
    gap: 0.75rem;
    align-items: center;
    min-width: 0;
  }

  .about div {
    flex: 1;
    min-width: 0;
  }

  .about p {
    overflow: hidden;
    font-weight: 650;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .about button {
    display: grid;
    flex: none;
    place-items: center;
    width: 2.75rem;
    height: 2.75rem;
    padding: 0;
    border: 0;
    border-radius: var(--corner);
    background: none;
    color: inherit;
    cursor: pointer;
  }

  .about button:focus-visible {
    outline-offset: -3px;
  }

  svg {
    width: 1.1rem;
    fill: none;
    stroke: currentcolor;
    stroke-width: 1.8;
    stroke-linecap: round;
  }

  textarea {
    box-sizing: border-box;
    width: 100%;
    min-width: 0;
    max-height: 10rem;
    padding: 0.7rem 0.8rem;
    border: 2px solid var(--line);
    border-radius: var(--corner);
    background: none;
    color: inherit;
    font: inherit;
    resize: none;
    field-sizing: content;
  }

  textarea:focus-visible {
    outline-offset: -2px;
  }

  textarea::placeholder {
    color: var(--ink-soft);
    opacity: 1;
  }
</style>
