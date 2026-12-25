<!-- Être prévenu sur cet appareil : le choix dans « Mon compte », ou la proposition. -->
<script lang="ts">
  import { messageFor, text } from '../lib/messages.ts';
  import type { Notify } from '../lib/notify.svelte.ts';
  import { CoreError } from '../core/types.ts';

  let { notify, offer = false }: { notify: Notify; offer?: boolean } = $props();

  let busy = $state(false);
  let failure = $state('');

  async function attempt(action: () => Promise<void>) {
    busy = true;
    failure = '';
    try {
      await action();
    } catch (error) {
      failure = error instanceof CoreError ? messageFor(error.code, 'other') : text.notify.failed;
    } finally {
      busy = false;
    }
  }
</script>

{#if notify.state === 'on'}
  <p>{text.notify.on}</p>
  <button
    type="button"
    class="button small"
    disabled={busy}
    onclick={() => attempt(() => notify.turnOff())}
  >
    {text.notify.turnOff}
  </button>
{:else if notify.state === 'blocked'}<p>{text.notify.blocked}</p>
{:else}
  <p>
    {notify.state === 'install' ? text.notify.install : offer ? text.notify.offer : text.notify.hint}
  </p>
  <p class="choices">
    {#if notify.state === 'off'}
      <button
        type="button"
        class="button small"
        disabled={busy}
        onclick={() => attempt(() => notify.turnOn())}
      >
        {text.notify.turnOn}
      </button>
    {/if}
    {#if offer}
      <button type="button" class="button small" onclick={() => notify.later()}>
        {text.notify.later}
      </button>
    {/if}
  </p>
{/if}
{#if failure}<p role="alert" class="error">{failure}</p>{/if}

<style>
  p {
    margin: 0 0 0.75rem;
  }

  .choices {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    margin: 0;
  }
</style>
