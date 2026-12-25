<script lang="ts">
  import { messageFor, remaining, text } from '../lib/messages.ts';
  import { codeOf, type Session } from '../lib/session.svelte.ts';
  import QrCode from '../parts/QrCode.svelte';
  import Title from '../parts/Title.svelte';

  let { session }: { session: Session } = $props();

  /** Le temps entre deux questions au serveur : un téléphone nous a-t-il fait entrer ? */
  const PAUSE = 2_000;

  let shown = $state.raw<Awaited<ReturnType<Session['arrive']>>>();
  let failure = $state('');
  let expired = $state(false);
  let now = $state(Date.now());
  const seconds = $derived(shown ? Math.ceil((shown.until - now) / 1_000) : 0);

  async function create() {
    shown = undefined;
    failure = '';
    expired = false;
    try {
      const created = await session.arrive();
      now = Date.now();
      shown = created;
    } catch (error) {
      failure = messageFor(codeOf(error), 'other');
    }
  }

  $effect(() => {
    const timer = setInterval(() => (now = Date.now()), 1_000);
    return () => clearInterval(timer);
  });

  $effect(() => {
    if (!shown) return;
    let timer = setTimeout(ask, PAUSE);
    let left = false;
    async function ask() {
      try {
        if (await session.collect()) return;
      } catch (error) {
        const code = codeOf(error);
        if (left) return;
        // Sans réseau, le code affiché reste bon : la question suivante le dira.
        if (code !== 'network') {
          expired = code === 'expired';
          if (!expired) failure = messageFor(code, 'other');
          shown = undefined;
          return;
        }
      }
      if (!left) timer = setTimeout(ask, PAUSE);
    }
    return () => {
      left = true;
      clearTimeout(timer);
    };
  });

  void create();
</script>

<a href="#connexion">{text.back}</a>
<Title text={text.arrival.title} />
{#if failure}
  <p role="alert" class="error">{failure}</p>
  <button type="button" class="button primary" onclick={create}>{text.arrival.retry}</button>
{:else if expired || (shown && seconds <= 0)}
  <p role="alert">{text.arrival.expired}</p>
  <button type="button" class="button primary" onclick={create}>{text.arrival.again}</button>
{:else if !shown}
  <p class="soft">{text.arrival.busy}</p>
{:else}
  <ol>
    {#each text.arrival.steps as step (step)}<li>{step}</li>{/each}
  </ol>
  <QrCode squares={shown.squares} label={text.arrival.qrCode} />
  <p class="soft">{remaining(seconds)}</p>
{/if}

<style>
  ol {
    margin: 0 0 1.5rem;
    padding-left: 1.5rem;
  }

  li {
    margin-bottom: 0.5rem;
  }

  .soft {
    text-align: center;
    font-variant-numeric: tabular-nums;
  }
</style>
