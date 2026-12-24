<script lang="ts">
  import { untrack } from 'svelte';
  import type { Device } from '../core/types.ts';
  import { lastSeen, messageFor, sizeOf, text } from '../lib/messages.ts';
  import { codeOf, type Session } from '../lib/session.svelte.ts';
  import Confirm from '../parts/Confirm.svelte';
  import CopyButton from '../parts/CopyButton.svelte';
  import Title from '../parts/Title.svelte';

  let { session }: { session: Session } = $props();

  const { id, name } = untrack(() => session.account!);

  let devices = $state.raw<Device[]>([]);
  let failure = $state('');

  async function attempt(action: () => Promise<void>) {
    failure = '';
    try {
      await action();
    } catch (error) {
      failure = messageFor(codeOf(error), 'other');
    }
  }

  const refresh = () => attempt(async () => void (devices = await session.devices()));
  void refresh();

  const disconnect = (device: Device) =>
    attempt(async () => {
      await session.disconnect(device.id);
      devices = await session.devices();
    });

  /** Sans importance si elle manque : la liste des appareils dit déjà la panne. */
  let storage = $state.raw<{ used: number; limit: number }>();
  const measure = () => session.storageUse().then((use) => (storage = use), codeOf);
  void measure();

  function whenBack() {
    if (document.visibilityState === 'visible') void refresh();
  }
</script>

<svelte:document onvisibilitychange={whenBack} />

<a href="#accueil">{text.back}</a>
<Title text={name} tab={text.account.tab} />
<section>
  <h2>{text.account.id}</h2>
  <p class="id"><strong>{id}</strong> <CopyButton content={id} /></p>
  <p class="soft">{text.account.idUse}</p>
</section>

<section>
  <h2>{text.account.devices}</h2>
  <ul>
    {#each devices as device (device.id)}
      <li>
        <div>
          <strong>{device.name ?? text.account.unknownDevice}</strong>
          <p class="soft">
            {device.current ? text.account.current : lastSeen(device.lastSeenAt, Date.now() / 1000)}
          </p>
        </div>
        {#if !device.current}
          <button
            type="button"
            class={['button small', { danger: !device.verified }]}
            onclick={() => disconnect(device)}
          >
            {text.account.disconnect}
          </button>
        {/if}
        {#if !device.verified}<p class="error">{text.account.unverified}</p>{/if}
      </li>
    {/each}
  </ul>
  {#if failure}
    <p role="alert" class="error">{failure}</p>
    <button type="button" class="button small" onclick={refresh}>{text.account.retry}</button>
  {/if}
</section>

{#if storage}
  <p class="storage">
    {text.account.storageUse(sizeOf(storage.used), sizeOf(storage.limit))}
  </p>
{/if}

<section>
  <h2>{text.account.secrets}</h2>
  <p class="links">
    <a href="#recuperation">{text.account.changePassword}</a>
    <a href="#compte/code">{text.account.renewCode}</a>
  </p>
</section>

<section class="actions">
  <Confirm
    button={text.account.logout}
    title={text.account.logoutTitle}
    text={text.account.logoutReminder(id)}
    cancel={text.account.stay}
    action={text.account.logout}
    onconfirm={() => session.logout()}
  />
  <a class="button danger" href="#compte/supprimer">{text.account.delete}</a>
</section>

<style>
  section {
    margin: 2rem 0;
  }

  .storage {
    margin: 2rem 0;
  }

  .id {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem 1rem;
    align-items: center;
    margin: 0.25rem 0;
  }

  .id strong {
    font-size: 1.65rem;
    letter-spacing: 0.06em;
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: flex;
    flex-wrap: wrap;
    gap: 0.25rem 1rem;
    align-items: center;
    justify-content: space-between;
    padding: 0.85rem 0;
    border-bottom: 1px solid var(--line);
  }

  li p {
    margin: 0;
  }

  .links {
    display: grid;
    justify-items: start;
    margin: 0.25rem 0;
  }

  .links a {
    padding: 0.6rem 0;
  }
</style>
