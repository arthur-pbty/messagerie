<script lang="ts">
  import type { Message } from '../core/types.ts';
  import { momentOf, timeOf } from '../lib/dates.ts';
  import { parts } from '../lib/links.ts';
  import type { Files } from '../lib/files.svelte.ts';
  import { messageFor, summary, text } from '../lib/messages.ts';
  import type { Shown } from '../lib/thread.svelte.ts';
  import Attachment from './Attachment.svelte';
  import CallLine from './CallLine.svelte';
  import Quote from './Quote.svelte';
  import Reactions from './Reactions.svelte';

  let {
    message,
    files,
    online,
    quoted,
    friend,
    last,
    read,
    friends,
    stop,
    reached,
    onactions,
    onfollow,
    onreact,
    ondiscard,
    onopen,
    oncancel,
    onretry,
    onreached,
    onfocus,
    oncall,
    now,
  }: {
    message: Shown;
    files: Files;
    online: boolean;
    /** Le message cité. `null` : introuvable. `undefined` : pas encore trouvé. */
    quoted: Message | null | undefined;
    /** Le nom de l'ami. */
    friend: string;
    /** Le dernier d'une suite : lui seul porte l'heure. */
    last: boolean;
    /** Le dernier de nos messages que l'ami a lu. */
    read: boolean;
    friends: boolean;
    /** Le clavier s'arrête sur lui. Les flèches mènent aux autres. */
    stop: boolean;
    /** Une citation vient de mener ici. */
    reached: boolean;
    onactions: (anchor: Element) => void;
    onfollow: () => void;
    onreact: (emoji: string | null) => void;
    ondiscard: () => void;
    /** Voir la photo en grand. */
    onopen: () => void;
    /** Ne plus envoyer ce fichier. */
    oncancel: () => void;
    onretry: () => void;
    onreached: () => void;
    /** Le clavier est sur le bouton « Actions ». */
    onfocus: () => void;
    /** Rappeler. */
    oncall: (video: boolean) => void;
    /** En secondes depuis 1970. */
    now: number;
  } = $props();

  const id = $props.id();
  /** Pour les navigateurs qui ne disent pas ce qui a touché l'écran. */
  const touch = matchMedia('(pointer: coarse)').matches;

  const authorOf = ({ fromMe }: Message) => (fromMe ? text.conversation.me : friend);
  const readable = $derived(message.kind === 'text' || message.kind === 'file');
  const notice = $derived(readable ? '' : summary(message));
  const pictured = $derived(message.file?.kind === 'image' || message.file?.kind === 'video');
  const failure = $derived(message.outgoing?.failure ?? '');
  /** Pour ces erreurs, le même fichier serait refusé de nouveau. */
  const hopeless = $derived(['invalid_file', 'file_too_large', 'not_friends'].includes(failure));
  /** Il attend d'être sur le serveur pour être programmé. */
  const leaves = $derived(message.outgoing?.post.at);
  const time = $derived(last && message.at !== null ? timeOf(message.at) : '');

  const under = $derived(
    [
      time,
      message.edited && text.message.edited,
      last && message.lasts !== null && text.message.vanishing,
    ]
      .filter(Boolean)
      .join(', '),
  );

  function touched(event: MouseEvent & { currentTarget: Element }) {
    const { target, currentTarget } = event;
    const finger = 'pointerType' in event && event.pointerType ? event.pointerType === 'touch' : touch;
    const elsewhere = (target as Element).closest('a, button, input, video') || getSelection()?.toString();
    if (finger && !elsewhere && message.seq !== null) onactions(currentTarget);
  }
</script>

<div
  class={[
    'message',
    failure ? 'refused' : message.state,
    { mine: message.fromMe, last, reached, attached: message.file },
  ]}
  data-id={message.id}
  tabindex="-1"
  onanimationend={onreached}
>
  <span class="visually-hidden">{authorOf(message)} :</span>
  <div class="row">
    <!-- Le clavier et le lecteur d'écran ont le bouton « Actions ». -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class={['text', { notice, pictured }]} onclick={touched}>
      {#if message.replyTo}
        {#if quoted}
          <button type="button" class="follow" onclick={onfollow}>
            <span class="visually-hidden">{text.message.inReplyTo}</span>
            <Quote message={quoted} author={authorOf(quoted)} />
          </button>
        {:else}
          <Quote message={quoted} author="" />
        {/if}
      {/if}
      <div id="{id}-said">
        {#if message.file}<Attachment {message} {files} {onopen} {oncancel} />{/if}
        {#if message.call}
          <CallLine
            call={message.call}
            fromMe={message.fromMe}
            oncall={friends ? oncall : undefined}
          />
        {:else if !message.file || message.text}
          <p class="said" dir="auto">{#if notice}{notice}{:else}{#each parts(message.text) as part, index (index)}{#if typeof part === 'string'}{part}{:else}<a href={part.href} target="_blank" rel="noopener noreferrer">{part.href}</a>{/if}{/each}{/if}</p>
        {/if}
      </div>
    </div>
    {#if message.seq !== null}
      <!-- Garder le clavier là où la personne écrivait. -->
      <button
        type="button"
        class="more"
        data-key={message.key}
        aria-label={text.actions.title}
        aria-describedby="{id}-said"
        aria-haspopup="dialog"
        aria-live="off"
        tabindex={stop ? 0 : -1}
        {onfocus}
        onpointerdown={(event) => event.preventDefault()}
        onclick={(event) => onactions(event.currentTarget)}
      >
        <svg viewBox="0 0 16 16" aria-hidden="true">
          <circle cx="3" cy="8" r="1.4" /><circle cx="8" cy="8" r="1.4" />
          <circle cx="13" cy="8" r="1.4" />
        </svg>
      </button>
    {/if}
  </div>
  {#if message.reactions.length}
    <Reactions reactions={message.reactions} {friend} disabled={!friends} {onreact} />
  {/if}
  {#if failure}
    <p class="under error" role="alert">
      {messageFor(failure, 'other')}
      {#if !hopeless}
        <button type="button" onclick={onretry}>{text.conversation.again}</button>
      {/if}
      <button type="button" onclick={oncancel}>{text.conversation.discard}</button>
    </p>
  {:else if message.outgoing}
    {#if leaves !== undefined}
      <p class="under">{text.schedule.willLeave(momentOf(leaves, now))}</p>
    {:else if !online}
      <p class="under">{text.conversation.waiting}</p>
    {/if}
  {:else if message.state === 'refused' || message.state === 'lost'}
    <p class="under error">
      {message.state === 'lost' ? messageFor('file_gone', 'other') : text.conversation.refused}
      <button type="button" onclick={ondiscard}>{text.conversation.discard}</button>
    </p>
  {:else if last && message.at === null}
    <p class="under late">
      {message.unsaved ? text.conversation.saving : text.conversation.waiting}
    </p>
  {:else if under || read}
    <p class="under">
      {under}{#if read}<span class="read">{text.conversation.read}</span>{/if}
    </p>
  {/if}
</div>

<style>
  .message {
    display: flex;
    flex-direction: column;
    align-items: start;
    margin-bottom: 0.2rem;
  }

  .message:focus {
    outline: none;
  }

  .mine {
    align-items: end;
  }

  .last,
  .lost,
  .refused {
    margin-bottom: 0.9rem;
  }

  p {
    margin: 0;
  }

  .row {
    display: flex;
    gap: 0.25rem;
    align-items: center;
    width: 100%;
  }

  .mine .row {
    flex-direction: row-reverse;
  }

  .text {
    box-sizing: border-box;
    min-width: 0;
    max-width: min(85%, 34rem);
    padding: 0.4rem 0.75rem;
    border: 2px solid transparent;
    border-radius: var(--corner);
    background: var(--gum) border-box;
  }

  .said {
    white-space: pre-wrap;
  }

  .text.pictured {
    padding: 0.3rem;
  }

  /* La légende prend la largeur de la photo, sans l'élargir. */
  .pictured .said,
  .pictured .follow,
  .pictured :global(.quote) {
    box-sizing: border-box;
    width: 0;
    min-width: 100%;
    padding-inline: 0.45rem;
  }

  .pictured .said {
    padding-block: 0.25rem 0.1rem;
  }

  .said a {
    color: inherit;
    unicode-bidi: isolate;
  }

  .mine .text {
    background: var(--lining) border-box;
    color: #ffffff;
  }

  .lost .text,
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

  /* Un coup de surligneur sur le message qu'on cherchait. */
  .reached .text {
    animation: reached 2s;
  }

  @keyframes reached {
    0%,
    70% {
      background: var(--marker) border-box;
      color: var(--on-marker);
    }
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

  .under button {
    padding: 0.25rem;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    text-decoration: underline;
    cursor: pointer;
  }

  .follow {
    display: block;
    width: 100%;
    margin: 0.2rem 0 0.4rem;
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .mine .follow:focus-visible,
  .mine .said a:focus-visible {
    outline-color: #ffffff;
    outline-offset: 0;
  }

  .more {
    display: grid;
    flex: none;
    place-items: center;
    width: 2rem;
    height: 2rem;
    padding: 0;
    border: 0;
    border-radius: var(--corner);
    background: none;
    color: var(--ink-soft);
    cursor: pointer;
  }

  .more svg {
    width: 1.1rem;
    fill: currentcolor;
  }

  .more:not(:focus-visible) {
    opacity: 0;
  }

  .message:hover .more {
    opacity: 1;
  }

  .more:hover {
    background: var(--gum);
  }

  /* Un doigt touche le message lui-même : le bouton ne prend pas de place. */
  @media (hover: none) {
    /* Toucher une photo l'ouvre : il reste à montrer le bouton. */
    .attached .more {
      opacity: 1;
    }

    .message:not(.attached) .more:not(:focus-visible) {
      position: absolute;
      width: 1px;
      height: 1px;
      overflow: hidden;
      clip-path: inset(50%);
    }
  }

  .read {
    font-weight: 650;
  }

  .read:not(:first-child),
  .under:not(:empty) .read {
    margin-left: 0.4em;
  }
</style>
