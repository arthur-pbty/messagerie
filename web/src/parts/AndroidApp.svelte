<!-- L'app à installer, proposée dans le navigateur d'un téléphone Android. -->
<script lang="ts">
  import { text } from '../lib/messages.ts';

  let { friend }: { /** Celui dont le lien est ouvert ici. */ friend?: string } = $props();

  /** Le serveur n'a pas forcément l'app. */
  async function isOffered(): Promise<boolean> {
    if (!/Android/.test(navigator.userAgent)) return false;
    const answer = await fetch('/android/version.txt').catch(() => undefined);
    return answer?.ok ?? false;
  }
  const offered = isOffered();
</script>

{#await offered then yes}
  {#if yes}
    <section>
      <h2>{text.android.title}</h2>
      <p>{text.android.why}</p>
      <p><a class="button" href="/android/messagerie.apk">{text.android.download}</a></p>
      <ol>
        {#each text.android.steps as step (step)}<li>{step}</li>{/each}
        {#if friend}<li>{text.android.again(friend)}</li>{/if}
      </ol>
    </section>
  {/if}
{/await}

<style>
  section {
    margin: 2.5rem 0 0;
  }

  ol {
    display: grid;
    gap: 0.375rem;
    margin: 0;
    padding-inline-start: 1.25rem;
  }
</style>
