<script lang="ts">
  import { untrack } from 'svelte';
  import type { Device } from '../core/types.ts';
  import { lastSeen, messageFor, text } from '../lib/messages.ts';
  import { codeOf, type Session } from '../lib/session.svelte.ts';
  import CopyButton from '../parts/CopyButton.svelte';
  import Title from '../parts/Title.svelte';

  let { session }: { session: Session } = $props();

  const { id, name } = untrack(() => session.account!);

  let devices = $state.raw<Device[]>([]);
  let failure = $state('');
  let leaving: HTMLDialogElement;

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

  function logout() {
    leaving.close();
    void attempt(() => session.logout());
  }

  function whenBack() {
    if (document.visibilityState === 'visible') void refresh();
  }
</script>

<svelte:document onvisibilitychange={whenBack} />

<Title text={name} />
<section>
  <h2>{text.home.id}</h2>
  <p class="id"><strong>{id}</strong> <CopyButton content={id} /></p>
  <p class="soft">{text.home.idUse}</p>
</section>

<section>
  <h2>{text.home.devices}</h2>
  <ul>
    {#each devices as device (device.id)}
      <li>
        <div>
          <strong>{device.name ?? text.home.unknownDevice}</strong>
          <p class="soft">
            {device.current ? text.home.current : lastSeen(device.lastSeenAt, Date.now() / 1000)}
          </p>
        </div>
        {#if !device.current}
          <button
            type="button"
            class={['button small', { danger: !device.verified }]}
            onclick={() => disconnect(device)}
          >
            {text.home.disconnect}
          </button>
        {/if}
        {#if !device.verified}<p class="error">{text.home.unverified}</p>{/if}
      </li>
    {/each}
  </ul>
  {#if failure}
    <p role="alert" class="error">{failure}</p>
    <button type="button" class="button small" onclick={refresh}>{text.home.retry}</button>
  {/if}
</section>

<p class="actions">
  <a class="button" href="#recuperation">{text.home.changePassword}</a>
  <button type="button" class="button" onclick={() => leaving.showModal()}>
    {text.home.logout}
  </button>
</p>

<dialog bind:this={leaving} aria-labelledby="leaving">
  <h2 id="leaving">{text.home.logoutTitle}</h2>
  <p>{text.home.logoutReminder(id)}</p>
  <p class="actions">
    <button type="button" class="button primary" onclick={() => leaving.close()}>
      {text.home.stay}
    </button>
    <button type="button" class="button" onclick={logout}>{text.home.logout}</button>
  </p>
</dialog>

<style>
  section {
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

  dialog h2 {
    margin-top: 0;
  }
</style>
