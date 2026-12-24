<script lang="ts">
  import type { Conversation } from '../core/types.ts';
  import { messageFor, remaining, text } from '../lib/messages.ts';
  import { codeOf, type Session } from '../lib/session.svelte.ts';
  import CopyButton from '../parts/CopyButton.svelte';
  import Field from '../parts/Field.svelte';
  import QrCode from '../parts/QrCode.svelte';
  import Title from '../parts/Title.svelte';

  let { session }: { session: Session } = $props();

  let link = $state.raw<Awaited<ReturnType<Session['invite']>>>();
  let failure = $state('');
  /** Les amis d'avant le premier lien. */
  let known = $state.raw<Set<string>>();
  let now = $state(Date.now());
  const seconds = $derived(link ? Math.ceil((link.until - now) / 1_000) : 0);

  async function create() {
    link = undefined;
    failure = '';
    try {
      const created = await session.invite();
      known ??= new Set(session.conversations.filter(isFriend).map(({ id }) => id));
      now = Date.now();
      link = created;
    } catch (error) {
      failure = messageFor(codeOf(error), 'other');
    }
  }

  $effect(() => {
    const timer = setInterval(() => (now = Date.now()), 1_000);
    return () => clearInterval(timer);
  });

  // Quand le lien sert, un nouvel ami arrive : autant ouvrir sa discussion.
  const isFriend = ({ status }: Conversation) => status === 'friends';
  $effect(() => {
    const before = known;
    if (!before) return;
    const arrived = session.conversations.find((one) => isFriend(one) && !before.has(one.id));
    if (arrived) session.openConversation(arrived.id);
  });

  void create();

  function share(url: string) {
    // Un refus veut dire que la personne a changé d'avis.
    navigator.share({ text: text.add.toShare, url }).catch(() => {});
  }
</script>

<a href="#accueil">{text.back}</a>
<Title text={text.add.title} />
{#if failure}
  <p role="alert" class="error">{failure}</p>
  <button type="button" class="button primary" onclick={create}>{text.add.retry}</button>
{:else if !link}
  <p class="soft">{text.add.busy}</p>
{:else if seconds <= 0}
  <p role="alert">{text.add.expired}</p>
  <button type="button" class="button primary" onclick={create}>{text.add.again}</button>
{:else}
  <p>{text.add.use}</p>
  <Field label={text.add.link} readonly value={link.url} />
  <div class="row">
    {#if 'share' in navigator}
      <button type="button" class="button small primary" onclick={() => share(link!.url)}>
        {text.add.share}
      </button>
    {/if}
    <CopyButton content={link.url} />
    <span class="soft">{remaining(seconds)}</span>
  </div>
  <p class="scan">{text.add.scan}</p>
  <QrCode squares={link.squares} label={text.add.qrCode} />
{/if}

<style>
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 0.75rem;
    align-items: center;
    margin-top: -0.75rem;
  }

  .row span {
    margin-left: auto;
    font-variant-numeric: tabular-nums;
  }

  .scan {
    margin: 2.5rem 0 1rem;
  }
</style>
