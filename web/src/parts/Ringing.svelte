<script lang="ts">
  import type { Attachment } from 'svelte/attachments';
  import type { Conversation } from '../core/types.ts';
  import type { Call } from '../lib/call.svelte.ts';
  import { closing } from '../lib/dialogs.ts';
  import { nameOf } from '../lib/friends.ts';
  import { text } from '../lib/messages.ts';
  import { ring } from '../lib/ringtone.ts';
  import CallIcon from './CallIcon.svelte';
  import Portrait from './Portrait.svelte';

  /** Quelqu'un appelle : un panneau au-dessus de tout, quel que soit l'écran. */
  let { call, conversation }: { call: Call; conversation: Conversation } = $props();

  const id = $props.id();
  let who: HTMLElement;
  $effect(() => ring('incoming'));

  const show: Attachment<HTMLDialogElement> = (element) => {
    // Derrière une boîte ouverte, on ne pourrait pas le toucher. Sinon, le clavier
    // reste où il est : la personne était peut-être en train d'écrire.
    if (document.querySelector('dialog:modal')) {
      element.showModal();
      // Pas sur « Répondre » : une touche déjà en route décrocherait.
      who.focus();
    } else element.open = true;
  };
</script>

<dialog
  role="alertdialog"
  aria-labelledby="{id}-who"
  oncancel={(event) => event.preventDefault()}
  {@attach show}
  out:closing|global
>
  <div class="who">
    <Portrait id={conversation.friend} />
    <p id="{id}-who" role="alert" tabindex="-1" bind:this={who}>
      {text.call.incoming(nameOf(conversation), call.video)}
    </p>
  </div>
  {#if call.problem && call.problem !== 'camera'}
    <p role="alert" class="error">{text.voice.problem[call.problem]}</p>
  {/if}
  <div class="choices">
    {#if call.video}
      <button type="button" class="button primary" onclick={() => call.answer(true)}>
        <CallIcon name="video" />{text.call.answer}
      </button>
      <button type="button" class="button wide" onclick={() => call.answer(false)}>
        {text.call.withoutCamera}
      </button>
    {:else}
      <button type="button" class="button primary" onclick={() => call.answer(false)}>
        <CallIcon name="audio" />{text.call.answer}
      </button>
    {/if}
    <button type="button" class="button danger" onclick={() => call.decline()}>
      <CallIcon name="hangUp" />{text.call.decline}
    </button>
  </div>
</dialog>

<style>
  dialog {
    box-sizing: border-box;
    position: fixed;
    z-index: 10;
    inset: 0.75rem 0.75rem auto;
    width: auto;
    max-width: 26rem;
    margin: 0 auto;
    padding: 1rem;
    border: 2px solid var(--action);
    border-radius: var(--corner);
    background: var(--paper);
    color: inherit;
    box-shadow: 0 0.5rem 2rem rgb(10 15 50 / 35%);
  }

  dialog::backdrop {
    background: rgb(10 15 50 / 60%);
  }

  .who {
    display: flex;
    gap: 0.9rem;
    align-items: center;
  }

  p {
    margin: 0;
  }

  .who p {
    font-size: 1.25rem;
    font-weight: 700;
    line-height: 1.25;
  }

  .who p:focus {
    outline: none;
  }

  .error {
    margin-top: 0.75rem;
  }

  .choices {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0.6rem;
    margin-top: 1rem;
  }

  .button {
    display: flex;
    gap: 0.5rem;
    align-items: center;
    justify-content: center;
    padding-inline: 0.5rem;
  }

  .wide {
    grid-row: 2;
    grid-column: 1 / -1;
  }
</style>
