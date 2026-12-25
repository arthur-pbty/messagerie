<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { Chosen, filesOf, LARGEST_FILE, MOST_AT_ONCE } from '../lib/chosen.svelte.ts';
  import { messageFor, sizeOf, text } from '../lib/messages.ts';
  import type { Post } from '../lib/outbox.svelte.ts';
  import { codeOf, type Session } from '../lib/session.svelte.ts';
  import type { Shown, Thread } from '../lib/thread.svelte.ts';
  import type { Prepared } from '../core/types.ts';
  import Quote from './Quote.svelte';
  import Recorder from './Recorder.svelte';
  import Schedule from './Schedule.svelte';

  let {
    session,
    id,
    thread,
    friend,
    tellsPresence,
    onsend,
  }: {
    session: Session;
    id: string;
    thread: Thread;
    /** Le nom de l'ami. */
    friend: string;
    /** L'ami peut savoir que nous écrivons. */
    tellsPresence: boolean;
    onsend: () => void;
  } = $props();

  /** Le clavier d'un téléphone n'a pas de Maj+Entrée, et cache la moitié de l'écran. */
  const touch = matchMedia('(pointer: coarse)').matches;
  /** En caractères, comme le noyau. */
  const LONGEST = 4_000;
  const MOST_SCHEDULED = 100;

  /** Ce que la dernière page n'a pas fini d'envoyer : le texte revient dans le champ. */
  function tellLost(): string {
    const lost = session.outbox.takeLost(id);
    if (!lost.length) return '';
    draft = [...lost.map(({ text }) => text.trim()), draft].filter(Boolean).join('\n');
    return text.conversation.lost(lost.flatMap(({ file }) => file ?? []));
  }

  let draft = $state(untrack(() => session.drafts.get(id)?.text ?? ''));
  let editing = $state.raw<Shown | null>(null);
  /** Ce qui était en cours d'écriture avant de modifier un message. */
  let aside = '';
  let failure = $state(untrack(tellLost));
  let chosen = $state.raw<Chosen[]>(untrack(() => session.drafts.get(id)?.chosen ?? []));
  /** Une photo se prépare encore. */
  let preparing = $state(false);
  let field: HTMLTextAreaElement;

  const { replyingTo } = $derived(thread);
  const quoted = $derived(replyingTo === null ? null : thread.quoted(replyingTo));

  $effect(() => {
    // Une modification abandonnée ne remplace pas ce qui était commencé.
    if (editing) return;
    session.drafts.set(id, { text: draft, replyTo: replyingTo, chosen });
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

  /** Un message qui ne partira pas rend son texte. */
  export function giveBack(written: string): void {
    if (!written) return;
    if (editing) aside = joined(written, aside);
    else draft = joined(written, draft);
    field.focus({ preventScroll: true });
  }

  const joined = (first: string, then: string) => (then ? `${first}\n${then}` : first);

  /** `asIs` : sans l'alléger, ni en retirer le lieu. */
  export function choose(files: File[], asIs = false): void {
    if (!files.length) return;
    stopEditing();
    const room = MOST_AT_ONCE - chosen.length;
    failure = files.length > room ? text.conversation.tooMany : '';
    const added = files.slice(0, room).map((file) => new Chosen(file, session.prepare, asIs));
    chosen = [...chosen, ...added];
    for (const one of added) {
      void one.ready.then(({ blob }) => {
        if (blob.size > LARGEST_FILE) {
          remove(one);
          failure = messageFor('file_too_large', 'other');
        } else if (one.unreadable && chosen.includes(one)) {
          failure = text.conversation.unreadable(one.name);
        }
      });
    }
    field.focus({ preventScroll: true });
  }

  let recording = $state(false);
  /** Rien d'écrit ni de choisi : autant parler. */
  const empty = $derived(!draft.trim() && !chosen.length && !editing);
  const canRecord = 'mediaDevices' in navigator && 'MediaRecorder' in window;

  function record() {
    failure = '';
    recording = true;
  }

  // Le micro va à l'appel. Ce qui était dit attend avec le brouillon.
  $effect(() => {
    if (session.calls.busy) recording = false;
  });

  function keep(voice: Prepared) {
    chosen = [...chosen, new Chosen(new File([voice.blob], voice.name), async () => voice)];
  }

  let mounted = true;
  $effect(() => () => (mounted = false));

  async function recorded(problem?: keyof typeof text.voice.problem) {
    recording = false;
    if (problem) failure = text.voice.problem[problem];
    await tick();
    focus(field);
  }

  function sendVoice(file: Prepared) {
    const replyTo = replyingTo;
    thread.replyTo(null);
    session.outbox.add(id, [{ text: '', file, ...(replyTo !== null && { replyTo }) }]);
    onsend();
    void recorded();
  }

  let scheduling = $state(false);

  function openSchedule() {
    menu.hidePopover();
    failure = '';
    if (draft.trim() || chosen.length) {
      scheduling = true;
    } else {
      failure = text.schedule.noMessage;
      field.focus({ preventScroll: true });
    }
  }

  function closeSchedule() {
    scheduling = false;
    field.focus({ preventScroll: true });
  }

  /** Rend pourquoi c'est impossible, ou rien. */
  async function schedule(at: number): Promise<string> {
    const count = Math.max(1, chosen.length) + (chosen.length > 1 && draft.trim() ? 1 : 0);
    if (session.scheduledCount + count > MOST_SCHEDULED) return text.schedule.tooMany;
    if (chosen.length) return sendFiles(at);
    const written = { text: draft, at, ...(replyingTo !== null && { replyTo: replyingTo }) };
    await session.send(id, written);
    draft = '';
    thread.replyTo(null);
    return '';
  }

  function remove(one: Chosen) {
    chosen = chosen.filter((other) => other !== one);
    one.forget();
  }

  function removed(one: Chosen) {
    remove(one);
    if (failure === text.conversation.unreadable(one.name)) failure = '';
    // La croix qui avait le clavier est partie avec le fichier.
    field.focus({ preventScroll: true });
  }

  function pasted(event: ClipboardEvent) {
    // Un texte copié dans un traitement de texte vient aussi avec son image.
    if (event.clipboardData?.types.includes('text/plain')) return;
    const files = filesOf(event.clipboardData);
    if (!files.length) return;
    event.preventDefault();
    choose(files);
  }

  const menuId = $props.id();
  let menu: HTMLElement;
  let attach = $state<HTMLElement>();

  /** Au-dessus du bouton. */
  function place() {
    const { left, top } = attach!.getBoundingClientRect();
    menu.style.setProperty('--left', `${left}px`);
    menu.style.setProperty('--bottom', `${innerHeight - top + 8}px`);
  }

  function pick(input: HTMLInputElement) {
    menu.hidePopover();
    input.click();
  }

  let pictures: HTMLInputElement;
  let anything: HTMLInputElement;

  function picked(input: HTMLInputElement, asIs = false) {
    const files = [...(input.files ?? [])];
    // Sinon, choisir deux fois le même ne ferait rien.
    input.value = '';
    choose(files, asIs);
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
    if (!draft.trim() && (editing || !chosen.length)) return;
    failure = '';
    if (editing) await saveEdit(editing, draft);
    else if (chosen.length) failure = await sendFiles();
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

  /**
   * Un seul fichier part avec le texte. Plusieurs partent un par un, puis le texte.
   * Rend pourquoi c'est impossible, ou rien.
   */
  async function sendFiles(at?: number): Promise<string> {
    if (preparing) return '';
    if ([...draft.trim()].length > LONGEST) return messageFor('invalid_message', 'other');
    const known = new Set(chosen.filter(({ unreadable }) => unreadable));
    preparing = true;
    const files = await Promise.all(chosen.map(({ ready }) => ready));
    preparing = false;
    // Entre-temps, un fichier trop lourd ou retiré : la personne décide à nouveau.
    if (files.length !== chosen.length || editing) return failure;
    // La personne n'a pas pu lire l'avertissement avant de toucher « Envoyer ».
    const surprise = chosen.find((one) => one.unreadable && !known.has(one));
    if (surprise) return text.conversation.unreadable(surprise.name);
    const alone = files.length === 1;
    const posts: Post[] = files.map((file) => ({ text: alone ? draft : '', file }));
    if (!alone && draft.trim()) posts.push({ text: draft });
    if (replyingTo !== null) posts[0]!.replyTo = replyingTo;
    if (at !== undefined) for (const post of posts) post.at = at;
    for (const one of chosen) one.forget();
    chosen = [];
    draft = '';
    thread.replyTo(null);
    session.outbox.add(id, posts);
    onsend();
    return '';
  }

  async function send(written: string) {
    session.typing.sent(id);
    const replyTo = replyingTo;
    draft = '';
    thread.replyTo(null);
    onsend();
    try {
      await thread.send({ text: written, ...(replyTo !== null && { replyTo }) });
    } catch (error) {
      draft = joined(written, draft);
      thread.replyTo(replyingTo ?? replyTo);
      failure = messageFor(codeOf(error), 'other');
    }
  }

  function wrote() {
    if (draft.trim() && !editing && tellsPresence) session.typing.wrote(id);
  }

  function onkeydown(event: KeyboardEvent) {
    // Pendant la saisie d'un caractère composé, Entrée le valide.
    if (event.isComposing) return;
    if (event.key === 'Enter' && !event.shiftKey && !touch) void submit(event);
    if (event.key === 'Escape') stop();
  }
</script>

{#if recording}
  <Recorder onsend={sendVoice} oncancel={recorded} onleave={(voice) => (mounted ? keep(voice) : session.keepVoice(id, voice))} />
{/if}
{#if scheduling}
  <Schedule onconfirm={schedule} onclose={closeSchedule} />
{/if}
<form onsubmit={submit} hidden={recording}>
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
  {#if chosen.length && !editing}
    <ul aria-label={text.conversation.chosen}>
      {#each chosen as one (one.key)}
        <li>
          {#if one.thumbnail}<img src={one.thumbnail} alt="" />{/if}
          <span class={{ 'visually-hidden': one.thumbnail }}>
            <span class="name" dir="auto">{one.name}</span>
            <span class="size">{sizeOf(one.size)}</span>
          </span>
          <button
            type="button"
            aria-label={text.conversation.remove(one.name)}
            onclick={() => removed(one)}
          >
            <svg viewBox="0 0 16 16" aria-hidden="true"><path d="m3.5 3.5 9 9m0-9-9 9" /></svg>
          </button>
        </li>
      {/each}
    </ul>
  {/if}
  {#if !editing}
    <button
      type="button"
      class="attach"
      aria-label={text.conversation.attach}
      popovertarget="{menuId}-menu"
      onpointerdown={(event) => event.preventDefault()}
      bind:this={attach}
    >
      <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 2.5v11M2.5 8h11" /></svg>
    </button>
  {/if}
  <div id="{menuId}-menu" class="menu" popover onbeforetoggle={place} bind:this={menu}>
    <button type="button" onclick={() => pick(pictures)}>{text.conversation.pictures}</button>
    <button type="button" onclick={() => pick(anything)}>{text.conversation.files}</button>
    <button type="button" onclick={openSchedule}>{text.schedule.title}</button>
  </div>
  <input type="file" accept="image/*,video/*" multiple hidden bind:this={pictures} onchange={() => picked(pictures)} />
  <input type="file" multiple hidden bind:this={anything} onchange={() => picked(anything, true)} />
  <textarea
    class={{ wide: editing }}
    rows={Math.min(6, draft.split('\n').length)}
    aria-label={text.conversation.write}
    placeholder={text.conversation.write}
    bind:value={draft}
    oninput={wrote}
    bind:this={field}
    {onkeydown}
    onpaste={pasted}
    {@attach focus}
  ></textarea>
  <!-- Sans cela, toucher le bouton refermerait le clavier. -->
  {#if empty && canRecord}
    <button
      type="button"
      class="button primary"
      aria-label={text.voice.record}
      onpointerdown={(event) => event.preventDefault()}
      onclick={record}
    >
      <svg viewBox="0 0 16 16" aria-hidden="true">
        <path d="M8 1.5a2 2 0 0 1 2 2V8a2 2 0 0 1-4 0V3.5a2 2 0 0 1 2-2zM3.5 7.5a4.5 4.5 0 0 0 9 0M8 12v2.5" />
      </svg>
    </button>
  {:else}
    <button
      class="button primary"
      aria-disabled={preparing}
      onpointerdown={(event) => event.preventDefault()}
    >
      {editing ? text.conversation.save : text.conversation.send}
    </button>
  {/if}
</form>

<style>
  form {
    display: grid;
    grid-template-columns: auto 1fr auto;
    gap: 0.6rem;
    align-items: end;
  }

  form[hidden] {
    display: none;
  }

  /* La même largeur pour « Envoyer » et le micro : le champ ne bouge pas. */
  .button {
    min-width: 6.6rem;
    min-height: 3.05rem;
  }

  .button svg {
    display: block;
    width: 1.5rem;
    height: 1.5rem;
    margin: 0 auto;
    stroke-width: 1.4;
    stroke-linejoin: round;
  }

  p {
    grid-column: 1 / -1;
    margin: 0;
  }

  .attach {
    display: grid;
    place-items: center;
    width: 2.75rem;
    height: 3.05rem;
    padding: 0;
    border: 0;
    border-radius: var(--corner);
    background: none;
    color: var(--action);
    cursor: pointer;
  }

  .attach svg {
    width: 1.5rem;
  }

  .attach:focus-visible {
    outline-offset: -3px;
  }


  .menu {
    position: fixed;
    inset: auto auto var(--bottom) var(--left);
    min-width: 12rem;
    margin: 0;
    padding: 0.5rem;
    border: 2px solid var(--action);
    border-radius: var(--corner);
    background: var(--paper);
    color: inherit;
  }

  .menu button {
    display: block;
    width: 100%;
    padding: 0.7rem 0.75rem;
    border: 0;
    border-radius: var(--corner);
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .menu button:focus-visible {
    outline-offset: -3px;
  }

  @media (hover: hover) {
    .attach:hover,
    .menu button:hover {
      background: var(--gum);
    }
  }

  /* Une seule ligne : dix fichiers ne doivent pas cacher la discussion. */
  ul {
    display: flex;
    grid-column: 1 / -1;
    gap: 0.6rem;
    margin: 0;
    padding: 0;
    list-style: none;
    overflow-x: auto;
  }

  li {
    display: flex;
    position: relative;
    flex: none;
    align-items: center;
    max-width: 15rem;
    height: 5rem;
    border-radius: var(--corner);
    background: var(--gum);
    overflow: hidden;
  }

  li img {
    width: 5rem;
    height: 5rem;
    object-fit: cover;
  }

  li > span:not(.visually-hidden) {
    min-width: 0;
    padding-left: 0.75rem;
    font-size: 0.95rem;
    line-height: 1.3;
  }

  .name {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
    font-weight: 650;
  }

  .size {
    color: var(--ink-soft);
  }

  li button {
    display: grid;
    flex: none;
    place-items: center;
    align-self: start;
    width: 2.25rem;
    height: 2.25rem;
    padding: 0;
    border: 0;
    border-radius: 0 0 0 var(--corner);
    background: var(--gum);
    color: inherit;
    cursor: pointer;
  }

  li img ~ button {
    position: absolute;
    top: 0;
    right: 0;
    background: #10174a;
    color: #ffffff;
  }

  li button:focus-visible {
    outline-offset: -4px;
  }

  li img ~ button:focus-visible {
    outline-color: #ffffff;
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

  /* Le bouton « Joindre » n'y est plus. */
  .wide {
    grid-column: 1 / 3;
  }

  textarea:focus-visible {
    outline-offset: -2px;
  }

  textarea::placeholder {
    color: var(--ink-soft);
    opacity: 1;
  }
</style>
