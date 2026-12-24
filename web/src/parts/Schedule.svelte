<script lang="ts">
  import { untrack } from 'svelte';
  import type { Attachment } from 'svelte/attachments';
  import type { Message } from '../core/types.ts';
  import { momentOf, suggestions, toField } from '../lib/dates.ts';
  import { messageFor, text } from '../lib/messages.ts';
  import { codeOf } from '../lib/session.svelte.ts';

  /** Choisir quand un message partira. */
  let {
    message,
    onconfirm,
    onclose,
  }: {
    /** Déjà programmé : son texte peut changer aussi. */
    message?: Message;
    /** `at` est en secondes depuis 1970. Rend pourquoi c'est impossible, ou rien. */
    onconfirm: (at: number, written: string) => Promise<string>;
    onclose: () => void;
  } = $props();

  const FURTHEST_SECONDS = 366 * 24 * 3_600;

  const id = $props.id();
  const words = text.schedule;
  const now = Date.now() / 1_000;
  const suggested = suggestions(new Date()).map(({ label, at }) => ({ label, value: toField(at) }));
  const planned = untrack(() => message?.at ?? 0);

  let written = $state(untrack(() => message?.text ?? ''));
  /** Comme l'écrit le champ. Vide tant que la date n'est pas complète. */
  let value = $state(planned > now ? toField(new Date(1_000 * planned)) : suggested[0]!.value);
  const at = $derived(new Date(value).getTime() / 1_000);
  let failure = $state('');
  let busy = $state(false);
  let dialog: HTMLDialogElement;

  const open: Attachment<HTMLDialogElement> = (element) => element.showModal();

  $effect(() => {
    void [value, written];
    failure = '';
  });

  function refusal(): string {
    if (Number.isNaN(at)) return words.noDate;
    const ahead = at - Date.now() / 1_000;
    if (ahead <= 0) return words.past;
    return ahead > FURTHEST_SECONDS ? words.tooFar : '';
  }

  async function submit(event: Event) {
    event.preventDefault();
    if (busy) return;
    failure = refusal();
    if (failure) return;
    busy = true;
    try {
      failure = await onconfirm(at, written);
      if (!failure) dialog?.close();
    } catch (error) {
      failure = messageFor(codeOf(error), 'other');
    } finally {
      busy = false;
    }
  }
</script>

<!-- Échap la ferme aussi. -->
<dialog aria-labelledby="{id}-title" bind:this={dialog} {onclose} {@attach open}>
  <form onsubmit={submit} novalidate>
    <h2 id="{id}-title">{words.title}</h2>
    {#if message}
      <label for="{id}-text">{words.message}</label>
      <textarea id="{id}-text" rows="3" bind:value={written}></textarea>
    {/if}
    <div class="suggested" role="group" aria-label={words.suggested}>
      {#each suggested as { label, value: proposed } (label)}
        <button type="button" aria-pressed={value === proposed} onclick={() => (value = proposed)}>
          {label}
        </button>
      {/each}
    </div>
    <label for="{id}-when">{words.when}</label>
    <input id="{id}-when" type="datetime-local" bind:value />
    {#if failure}<p role="alert" class="error">{failure}</p>{/if}
    <p class="choices">
      <button class="button primary" aria-disabled={busy}>
        {Number.isNaN(at) ? words.title : words.submit(momentOf(at, now))}
      </button>
      <button type="button" class="button" onclick={() => dialog.close()}>{words.cancel}</button>
    </p>
  </form>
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

  h2 {
    margin-bottom: 1rem;
  }

  label {
    display: block;
    margin-bottom: 0.4rem;
    font-weight: 650;
  }

  textarea,
  input {
    box-sizing: border-box;
    width: 100%;
    min-height: 3.05rem;
    padding: 0.6rem 0.8rem;
    border: 2px solid var(--line);
    border-radius: var(--corner);
    background: none;
    color: inherit;
    font: inherit;
  }

  textarea {
    max-height: 10rem;
    margin-bottom: 1rem;
    resize: none;
    field-sizing: content;
  }

  .suggested {
    display: grid;
    margin-bottom: 1rem;
    border: 2px solid var(--line);
    border-radius: var(--corner);
  }

  .suggested button {
    padding: 0.7rem 0.8rem;
    border: 0;
    border-radius: 2px;
    background: none;
    color: inherit;
    font: inherit;
    font-variant-numeric: tabular-nums;
    text-align: left;
    cursor: pointer;
  }

  .suggested button + button {
    border-top: 1px solid var(--line);
  }

  /* Un coup de surligneur, comme sur un agenda. */
  .suggested [aria-pressed='true'] {
    background: var(--marker);
    color: var(--on-marker);
    font-weight: 650;
  }

  .suggested button:focus-visible {
    outline-offset: -3px;
  }

  .suggested [aria-pressed='true']:focus-visible {
    outline-color: var(--on-marker);
  }

  @media (hover: hover) {
    .suggested button:not([aria-pressed='true']):hover {
      background: var(--gum);
    }
  }

  .error {
    margin: 0.6rem 0 0;
  }

  .choices {
    display: grid;
    gap: 0.6rem;
    margin: 1.25rem 0 0;
    text-wrap: balance;
  }
</style>
