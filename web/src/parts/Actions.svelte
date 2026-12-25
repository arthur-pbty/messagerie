<script lang="ts">
  import { untrack } from 'svelte';
  import type { Attachment } from 'svelte/attachments';
  import { messageFor, text } from '../lib/messages.ts';
  import { codeOf } from '../lib/session.svelte.ts';
  import type { Shown } from '../lib/thread.svelte.ts';

  /** Ce qu'on peut faire d'un message. */
  let {
    message,
    name,
    friends,
    anchor,
    onreact,
    onreply,
    onedit,
    ondeleteforall,
    ondeleteforme,
    onclose,
  }: {
    message: Shown;
    /** Celui de l'ami. */
    name: string;
    /** Sinon, il ne reste qu'à copier et à effacer pour soi. */
    friends: boolean;
    /** Le menu s'ouvre à côté. */
    anchor: Element;
    onreact: (emoji: string | null) => void;
    onreply: () => void;
    onedit: () => void;
    ondeleteforall: () => void;
    ondeleteforme: () => Promise<void>;
    onclose: () => void;
  } = $props();

  const QUICK = ['👍', '❤️', '😂', '😮', '😢', '🙏'];
  const GAP = 8;
  const COPIED_MILLISECONDS = 700;

  const words = text.actions;
  /** Ce menu-ci, même si un autre l'a déjà remplacé. */
  const closed = untrack(() => onclose);
  const mine = $derived(message.reactions.find(({ fromMe }) => fromMe)?.emoji);
  const alive = $derived(message.kind !== 'deleted');

  let view = $state<'actions' | 'emoji' | 'delete'>('actions');
  let typed = $state('');
  let failure = $state('');
  let busy = $state(false);
  let copied = $state(false);
  let dialog: HTMLDialogElement;

  const open: Attachment<HTMLDialogElement> = (element) => {
    element.showModal();
  };

  const focus = (element: HTMLElement) => element.focus({ preventScroll: true });

  /** Sous le message, ou au-dessus s'il n'y a pas la place. Sur un téléphone, le
      style l'emporte : en bas de l'écran. */
  function place() {
    const { left, right, top, bottom } = anchor.getBoundingClientRect();
    const { width, height } = dialog.getBoundingClientRect();
    const within = (at: number, size: number, room: number) =>
      Math.max(GAP, Math.min(at, room - size - GAP));
    const under = bottom + GAP + height < innerHeight - GAP;
    const x = message.fromMe ? right - width : left;
    const y = under ? bottom + GAP : top - GAP - height;
    dialog.style.setProperty('--x', `${within(x, width, innerWidth)}px`);
    dialog.style.setProperty('--y', `${within(y, height, innerHeight)}px`);
  }

  $effect(() => {
    void [view, failure];
    untrack(place);
  });

  /** Ferme d'abord : le clavier retourne où il était, puis où l'action l'envoie. */
  function done(act: () => void) {
    dialog.close();
    act();
  }

  const react = (emoji: string) => done(() => onreact(emoji === mine ? null : emoji));

  function emojiIn(written: string): string | undefined {
    // Écrite autrement, un vieux navigateur refuserait toute l'app.
    const one = new RegExp('^\\p{RGI_Emoji}$', 'v');
    // Certains claviers donnent la forme « texte » d'un emoji.
    return [written, `${written}\u{fe0f}`].find((emoji) => one.test(emoji));
  }

  function typing() {
    failure = '';
    const emoji = emojiIn(typed.trim());
    if (emoji) done(() => onreact(emoji));
  }

  function submit(event: Event) {
    event.preventDefault();
    failure = words.notEmoji;
  }

  async function copy() {
    await navigator.clipboard.writeText(message.text);
    copied = true;
    setTimeout(() => dialog?.close(), COPIED_MILLISECONDS);
  }

  async function deleteForMe() {
    if (busy) return;
    busy = true;
    failure = '';
    try {
      await ondeleteforme();
      dialog?.close();
    } catch (error) {
      failure = messageFor(codeOf(error), 'other');
    } finally {
      busy = false;
    }
  }

  function touched(event: MouseEvent) {
    // Le fond fait partie de la boîte, mais pas de son cadre.
    if (event.target !== dialog) return;
    const { left, right, top, bottom } = dialog.getBoundingClientRect();
    const { clientX: x, clientY: y } = event;
    if (x < left || x > right || y < top || y > bottom) dialog.close();
  }
</script>

<svelte:window onresize={place} />

<!-- Échap la ferme aussi. -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<dialog
  aria-label={view === 'delete' ? words.deleteTitle : words.title}
  bind:this={dialog}
  onclose={closed}
  onclick={touched}
  {@attach open}
>
  {#if view === 'delete'}
    <h2 tabindex="-1" {@attach focus}>{words.deleteTitle}</h2>
    <p>{words.forMeUse(name)}</p>
    {#if message.fromMe && friends && alive}<p>{words.forAllUse(name)}</p>{/if}
    {#if failure}<p role="alert" class="error">{failure}</p>{/if}
    <p class="choices">
      {#if message.fromMe && friends && alive}
        <button type="button" class="button danger" onclick={() => done(ondeleteforall)}>
          {words.forAll}
        </button>
      {/if}
      <button type="button" class="button danger" aria-disabled={busy} onclick={deleteForMe}>
        {words.forMe}
      </button>
      <button type="button" class="button primary" onclick={() => dialog.close()}>
        {words.cancel}
      </button>
    </p>
  {:else if view === 'emoji'}
    <form onsubmit={submit}>
      <label for="emoji">{words.emoji}</label>
      <input
        id="emoji"
        autocomplete="off"
        spellcheck="false"
        bind:value={typed}
        oninput={typing}
        {@attach focus}
      />
      {#if failure}<p role="alert" class="error">{failure}</p>{/if}
    </form>
  {:else}
    {#if friends && alive && message.kind !== 'call' && message.kind !== 'timer'}
      <div class="emojis" role="group" aria-label={words.react}>
        {#each QUICK as emoji (emoji)}
          <button type="button" aria-pressed={emoji === mine} onclick={() => react(emoji)}>
            {emoji}
          </button>
        {/each}
        <button type="button" aria-label={words.otherEmoji} onclick={() => (view = 'emoji')}>
          <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 2.5v11M2.5 8h11" /></svg>
        </button>
      </div>
      <button type="button" class="line" onclick={() => done(onreply)}>{words.reply}</button>
    {/if}
    {#if message.text}
      <button type="button" class="line" onclick={copy}>
        <span aria-live="polite">{copied ? words.copied : words.copy}</span>
      </button>
      {#if message.kind === 'text' && message.fromMe && friends}
        <button type="button" class="line" onclick={() => done(onedit)}>{words.edit}</button>
      {/if}
    {/if}
    <button type="button" class="line danger" onclick={() => (view = 'delete')}>
      {words.delete}
    </button>
  {/if}
</dialog>

<style>
  dialog {
    box-sizing: border-box;
    position: fixed;
    inset: var(--y) auto auto var(--x);
    width: max-content;
    max-width: 23rem;
    margin: 0;
    padding: 0.5rem;
    border: 2px solid var(--action);
    border-radius: var(--corner);
    background: var(--paper);
    color: inherit;
  }

  /* Le message reste visible pendant qu'on choisit. */
  dialog::backdrop {
    background: rgb(10 15 50 / 25%);
  }

  .emojis {
    display: flex;
    justify-content: space-between;
    margin-bottom: 0.25rem;
    padding-bottom: 0.25rem;
    border-bottom: 1px solid var(--line);
  }

  .emojis button {
    display: grid;
    flex: 1;
    place-items: center;
    min-width: 2.75rem;
    height: 2.75rem;
    padding: 0;
    border: 0;
    border-radius: var(--corner);
    background: none;
    color: inherit;
    font: inherit;
    font-size: 1.5rem;
    cursor: pointer;
  }

  .emojis [aria-pressed='true'] {
    background: var(--marker);
  }

  svg {
    width: 1.1rem;
    fill: none;
    stroke: currentcolor;
    stroke-width: 1.6;
    stroke-linecap: round;
  }

  .line {
    display: block;
    box-sizing: border-box;
    width: 100%;
    padding: 0.6rem 0.75rem;
    border: 0;
    border-radius: var(--corner);
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .line.danger {
    color: var(--red);
  }

  button:focus-visible {
    outline-offset: -3px;
  }

  @media (hover: hover) {
    .line:hover,
    .emojis button:not([aria-pressed='true']):hover {
      background: var(--gum);
    }
  }

  h2,
  form,
  dialog > p {
    margin: 0.75rem;
  }

  h2:focus {
    outline: none;
  }

  .choices {
    display: grid;
    gap: 0.6rem;
  }

  .choices button:focus-visible {
    outline-offset: 3px;
  }

  label {
    display: block;
    font-weight: 650;
  }

  input {
    box-sizing: border-box;
    width: 100%;
    margin-top: 0.4rem;
    padding: 0.6rem 0.8rem;
    border: 2px solid var(--line);
    border-radius: var(--corner);
    background: none;
    color: inherit;
    font: inherit;
    font-size: 1.4rem;
  }

  form p {
    margin: 0.5rem 0 0;
  }

  @media (max-width: 40rem) {
    dialog {
      inset: auto 0 0;
      width: 100%;
      max-width: none;
      padding-bottom: max(0.5rem, env(safe-area-inset-bottom));
      border-width: 2px 0 0;
      border-radius: 0;
    }

    .line {
      padding-block: 0.8rem;
    }
  }
</style>
