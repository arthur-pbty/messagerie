<script lang="ts">
  import { untrack } from 'svelte';
  import type { Attachment as Attach } from 'svelte/attachments';
  import type { Attachment } from '../core/types.ts';
  import { Shelved, type Files } from '../lib/files.svelte.ts';
  import { downloadFailure, text } from '../lib/messages.ts';

  /** Une photo en grand. */
  let {
    file,
    caption,
    files,
    onclose,
  }: { file: Attachment; caption: string; files: Files; onclose: () => void } = $props();

  const shelved = untrack(() => new Shelved(files, file));
  void shelved.load();
  $effect(() => shelved.cancel);

  let dialog: HTMLDialogElement;
  const open: Attach<HTMLDialogElement> = (element) => element.showModal();

  function touched({ target }: MouseEvent) {
    // À côté de la photo.
    if (!(target as Element).closest('img, button')) dialog.close();
  }
</script>

<!-- Échap la ferme aussi. -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<dialog
  aria-label={text.message.image}
  bind:this={dialog}
  {onclose}
  onclick={touched}
  {@attach open}
>
  <div class="frame">
    {#if shelved.url}<img src={shelved.url} alt={caption || text.message.image} />{/if}
  </div>
  {#if shelved.failure}<p role="alert">{downloadFailure(shelved.failure)}</p>{/if}
  <p class="choices">
    <button type="button" class="button" onclick={shelved.save}>{text.file.save}</button>
    <button type="button" class="button" onclick={() => dialog.close()}>{text.file.close}</button>
  </p>
</dialog>

<style>
  dialog {
    box-sizing: border-box;
    width: 100%;
    max-width: none;
    height: 100%;
    max-height: none;
    margin: 0;
    padding: 0;
    border: 0;
    background: #10174a;
    color: #ffffff;
  }

  dialog[open] {
    display: flex;
    flex-direction: column;
  }

  .frame {
    display: grid;
    flex: 1;
    grid-template-rows: 100%;
    place-items: center;
    min-height: 0;
    padding: 0.75rem;
  }

  img {
    max-width: 100%;
    max-height: 100%;
  }

  p {
    margin: 0;
    padding: 0 1.25rem 0.75rem;
    text-align: center;
  }

  .choices {
    display: flex;
    gap: 0.75rem;
    justify-content: center;
    padding-bottom: max(1rem, env(safe-area-inset-bottom));
  }

  .button {
    width: auto;
    min-width: 9rem;
    border-color: #ffffff;
    color: #ffffff;
  }

  .button:focus-visible {
    outline-color: #ffffff;
  }
</style>
