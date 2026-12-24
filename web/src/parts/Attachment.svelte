<script lang="ts">
  import type { Files } from '../lib/files.svelte.ts';
  import { text } from '../lib/messages.ts';
  import type { Shown } from '../lib/thread.svelte.ts';
  import FileCard from './FileCard.svelte';
  import Picture from './Picture.svelte';

  /** Le fichier d'un message. */
  let {
    message,
    files,
    onopen,
    oncancel,
  }: {
    message: Shown;
    files: Files;
    /** Voir la photo en grand. */
    onopen: () => void;
    /** Ne plus l'envoyer. */
    oncancel: () => void;
  } = $props();

  const { outgoing } = $derived(message);
  const file = $derived(message.file!);
  /** Ce navigateur ne sait pas la montrer : il reste à l'enregistrer. */
  let broken = $state(false);
</script>

{#key file.id}
  {#if (file.kind === 'image' || file.kind === 'video') && !broken}
    <Picture {file} {files} {outgoing} {onopen} {oncancel} onbroken={() => (broken = true)} />
  {:else if broken}
    <p>{file.kind === 'video' ? text.file.unplayable : text.file.unreadable}</p>
    <FileCard {file} {files} {outgoing} {oncancel} />
  {:else}
    <FileCard {file} {files} {outgoing} {oncancel} />
  {/if}
{/key}

<style>
  p {
    margin: 0.1rem 0 0.3rem;
  }
</style>
