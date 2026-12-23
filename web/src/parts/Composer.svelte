<script lang="ts">
  import { untrack } from 'svelte';
  import { messageFor, text } from '../lib/messages.ts';
  import { codeOf, type Session } from '../lib/session.svelte.ts';

  let {
    session,
    id,
    send,
  }: { session: Session; id: string; send: (text: string) => Promise<void> } = $props();

  /** Le clavier d'un téléphone n'a pas de Maj+Entrée, et cache la moitié de l'écran. */
  const touch = matchMedia('(pointer: coarse)').matches;

  let draft = $state(untrack(() => session.drafts.get(id) ?? ''));
  let failure = $state('');

  $effect(() => void session.drafts.set(id, draft));

  const focus = (field: HTMLElement) => {
    if (!touch) field.focus({ preventScroll: true });
  };

  async function submit(event: Event) {
    event.preventDefault();
    const written = draft;
    if (!written.trim()) return;
    draft = '';
    failure = '';
    try {
      await send(written);
    } catch (error) {
      draft = draft ? `${written}\n${draft}` : written;
      failure = messageFor(codeOf(error), 'other');
    }
  }

  function onkeydown(event: KeyboardEvent) {
    // Pendant la saisie d'un caractère composé, Entrée le valide.
    if (event.key === 'Enter' && !event.shiftKey && !event.isComposing && !touch) {
      void submit(event);
    }
  }
</script>

<form onsubmit={submit}>
  {#if failure}<p role="alert" class="error">{failure}</p>{/if}
  <textarea
    rows={Math.min(6, draft.split('\n').length)}
    aria-label={text.conversation.write}
    placeholder={text.conversation.write}
    bind:value={draft}
    {onkeydown}
    {@attach focus}
  ></textarea>
  <!-- Sans cela, toucher le bouton refermerait le clavier. -->
  <button class="button primary" onpointerdown={(event) => event.preventDefault()}>
    {text.conversation.send}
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
