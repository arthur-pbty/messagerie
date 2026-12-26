<script lang="ts">
  import { messageFor } from '../lib/messages.ts';
  import { codeOf } from '../lib/session.svelte.ts';

  /** Un bouton qui demande confirmation avant d'agir. */
  let {
    button,
    title,
    text,
    cancel,
    action,
    danger = false,
    small = false,
    describedby,
    before,
    onconfirm,
  }: {
    button: string;
    title: string;
    text: string;
    cancel: string;
    action: string;
    danger?: boolean;
    small?: boolean;
    /** L'ID de ce que ce bouton concerne, s'il y en a plusieurs. */
    describedby?: string;
    /** À vérifier d'abord. Rend `false` s'il n'y a rien à demander. */
    before?: () => Promise<boolean>;
    onconfirm: () => Promise<void>;
  } = $props();

  const id = $props.id();
  let dialog: HTMLDialogElement;
  let busy = $state(false);
  let failure = $state('');

  async function ask() {
    if (busy) return;
    busy = true;
    const needed = before ? await before() : true;
    busy = false;
    if (!needed) return;
    failure = '';
    dialog?.showModal();
  }

  async function confirm() {
    if (busy) return;
    busy = true;
    failure = '';
    try {
      await onconfirm();
      dialog?.close();
    } catch (error) {
      failure = messageFor(codeOf(error), 'other');
    } finally {
      busy = false;
    }
  }
</script>

<button
  type="button"
  class={['button', { danger, small }]}
  aria-describedby={describedby}
  onclick={ask}
>
  {button}
</button>

<dialog bind:this={dialog} aria-labelledby="{id}-title" aria-describedby="{id}-text">
  <h2 id="{id}-title">{title}</h2>
  <p id="{id}-text">{text}</p>
  {#if failure}<p role="alert" class="error">{failure}</p>{/if}
  <p class="actions">
    <button type="button" class="button primary" onclick={() => dialog.close()}>{cancel}</button>
    <button type="button" class={['button', { danger }]} aria-disabled={busy} onclick={confirm}>
      {action}
    </button>
  </p>
</dialog>

<style>
  dialog {
    box-sizing: border-box;
    width: calc(100% - 2.5rem);
    max-width: 25rem;
    padding: 1.5rem;
    border: 2px solid var(--action);
    border-radius: var(--corner);
    background: var(--paper);
    color: inherit;
  }

  dialog::backdrop {
    background: rgb(10 15 50 / 60%);
  }
</style>
