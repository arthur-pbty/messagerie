<script lang="ts">
  import { untrack } from 'svelte';
  import type { Device, Settings } from '../core/types.ts';
  import { durationOf, lastSeen, messageFor, sizeOf, text } from '../lib/messages.ts';
  import { codeOf, type Session } from '../lib/session.svelte.ts';
  import NativeApp from '../parts/NativeApp.svelte';
  import Confirm from '../parts/Confirm.svelte';
  import CopyButton from '../parts/CopyButton.svelte';
  import Duration from '../parts/Duration.svelte';
  import Notifications from '../parts/Notifications.svelte';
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

  const DAY = 24 * 3_600;
  /** Comme sur le serveur. Absents tant qu'il n'a pas répondu. */
  let settings = $state.raw<Settings>();
  let keep = $state<number | null>(null);
  let settingsFailure = $state('');
  let saved = $state(false);

  async function readSettings() {
    settingsFailure = '';
    try {
      const read = await session.settings();
      // Un choix en cours reste.
      if (keep === (settings?.keep ?? null)) keep = read.keep;
      settings = read;
    } catch (error) {
      // Relus en revenant sur la page : les anciens restent.
      if (!settings) settingsFailure = messageFor(codeOf(error), 'other');
    }
  }
  void readSettings();

  const shorter = $derived(
    settings !== undefined && keep !== null && (settings.keep === null || keep < settings.keep),
  );

  async function save(change: Partial<Settings>) {
    await session.changeSettings(change);
    settings = { ...settings!, ...change };
  }

  async function saveKeep() {
    await save({ keep });
    saved = true;
    void measure();
  }

  /** Dit s'il faut demander d'abord. Sinon, c'est appliqué. */
  async function applyKeep(): Promise<boolean> {
    settingsFailure = '';
    try {
      // Un autre appareil a pu la changer : sans le savoir, on ne dirait pas ce qui va disparaître.
      settings = await session.settings();
      if (shorter) return true;
      await saveKeep();
    } catch (error) {
      settingsFailure = messageFor(codeOf(error), 'other');
    }
    return false;
  }

  async function togglePresence(event: Event & { currentTarget: HTMLInputElement }) {
    const { currentTarget: box } = event;
    settingsFailure = '';
    try {
      await save({ presence: box.checked });
    } catch (error) {
      settingsFailure = messageFor(codeOf(error), 'other');
      // Rien n'a changé : la case non plus.
      box.checked = settings!.presence;
    }
  }

  function whenBack() {
    if (document.visibilityState !== 'visible') return;
    void refresh();
    void readSettings();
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

<NativeApp />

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

{#if session.notify.state !== 'silent'}
  <section>
    <h2>{text.notify.title}</h2>
    <Notifications notify={session.notify} />
  </section>
{/if}

<section>
  <h2>{text.account.privacy}</h2>
  {#if settings}
    <label class="check">
      <input
        type="checkbox"
        checked={settings.presence}
        aria-describedby="presence-hint"
        onchange={togglePresence}
      />
      {text.account.presence}
    </label>
    <p id="presence-hint" class="soft hint">{text.account.presenceHint}</p>
    <Duration
      label={text.account.keep}
      hint={text.account.keepHint}
      none={text.account.keepForever}
      choices={[30 * DAY, 7 * DAY, DAY]}
      bind:value={() => keep, (chosen) => ((keep = chosen), (saved = false))}
    />
    {#if keep !== settings.keep}
      <Confirm
        {...text.account.shorten(durationOf(keep ?? 0))}
        small
        danger={shorter}
        before={applyKeep}
        onconfirm={saveKeep}
      />
    {/if}
  {/if}
  <p role="status" class="soft">{saved ? text.account.keepSaved : ''}</p>
  {#if settingsFailure}
    <p role="alert" class="error">{settingsFailure}</p>
    {#if !settings}
      <button type="button" class="button small" onclick={readSettings}>{text.account.retry}</button>
    {/if}
  {/if}
</section>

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

  .check {
    display: flex;
    gap: 0.6rem;
    align-items: center;
    padding: 0.5rem 0;
    font-weight: 650;
  }

  .check input {
    flex: none;
    width: 1.35rem;
    height: 1.35rem;
    accent-color: var(--action);
  }

  .hint {
    margin: 0 0 1.25rem;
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
