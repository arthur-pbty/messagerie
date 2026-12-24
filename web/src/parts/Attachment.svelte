<script lang="ts">
  import type { Files } from '../lib/files.svelte.ts';
  import { text } from '../lib/messages.ts';
  import type { Shown } from '../lib/thread.svelte.ts';
  import FileCard from './FileCard.svelte';
  import Picture from './Picture.svelte';
  import Player from './Player.svelte';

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
  /** Ce navigateur ne sait pas le montrer : il reste à l'enregistrer. */
  let broken = $state(false);
  const onbroken = () => (broken = true);
</script>

{#key file.id}
  {#if (file.kind === 'image' || file.kind === 'video') && !broken}
    <Picture {file} {files} {outgoing} {onopen} {oncancel} {onbroken} />
  {:else if file.kind === 'voice' && !broken}
    <Player {file} {files} {outgoing} {oncancel} {onbroken} />
  {:else if broken}
    <p>{text.file.broken[file.kind]}</p>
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
