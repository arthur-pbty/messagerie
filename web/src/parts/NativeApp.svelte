<!-- L'app à installer, proposée dans le navigateur d'un téléphone Android, ou d'un ordinateur Windows ou Linux. -->
<script lang="ts">
  import { text } from '../lib/messages.ts';

  let { friend }: { /** Celui dont le lien est ouvert ici. */ friend?: string } = $props();

  /** `there` : ce qui n'est là que si le serveur a cette app. */
  const apps = [
    { runs: /Android/, there: '/android/version.txt', file: '/android/messagerie.apk', words: text.apps.android },
    { runs: /Windows NT 10/, there: '/windows/annonce.txt', file: '/windows/Messagerie-installer.exe', words: text.apps.windows },
    { runs: /Linux x86_64/, there: '/linux/annonce.txt', file: '/linux/messagerie.tar.gz', words: text.apps.linux },
  ];

  async function offered() {
    // Un téléphone qui demande la page pour ordinateur se dit sous Linux. Sa plateforme le trahit.
    const isOther = /Linux (?!x86_64)/.test(navigator.platform) && !/Android/.test(navigator.userAgent);
    const app = isOther ? undefined : apps.find(({ runs }) => runs.test(navigator.userAgent));
    const answer = app && (await fetch(app.there).catch(() => undefined));
    // La page d'accueil, à la place d'un fichier absent.
    const isPage = answer?.headers.get('content-type')?.includes('text/html');
    return answer?.ok && !isPage ? app : undefined;
  }
  const found = offered();
</script>

{#await found then app}
  {#if app}
    <section>
      <h2>{app.words.title}</h2>
      <p>{text.apps.why}</p>
      <p><a class="button" href={app.file}>{text.apps.download}</a></p>
      <ol>
        {#each app.words.steps as step (step)}<li>{step}</li>{/each}
        {#if friend}<li>{text.apps.again(friend)}</li>{/if}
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
