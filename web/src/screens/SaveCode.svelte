<script lang="ts">
  import { untrack } from 'svelte';
  import { messageFor, text } from '../lib/messages.ts';
  import { codeOf, type Session } from '../lib/session.svelte.ts';
  import CopyButton from '../parts/CopyButton.svelte';
  import Title from '../parts/Title.svelte';

  let { session }: { session: Session } = $props();

  // Gardés tels quels : le code disparaît du compte dès qu'il est confirmé.
  const { id, unconfirmedCode } = untrack(() => session.account!);
  const code = unconfirmedCode!;

  let written = $state(false);
  let failure = $state('');

  async function confirm() {
    try {
      await session.confirmCode();
    } catch (error) {
      failure = messageFor(codeOf(error), 'other');
    }
  }
</script>

<Title text={text.saveCode.title} />
<dl>
  <dt>{text.saveCode.id}</dt>
  <dd class="id"><mark>{id}</mark></dd>
  <dd class="soft">{text.saveCode.idUse}</dd>
  <dt>{text.saveCode.code}</dt>
  <dd class="code">
    {#each code.split('-') as group, index (index)}<mark>{group}</mark>{' '}{/each}
  </dd>
  <dd class="soft">{text.saveCode.codeUse}</dd>
</dl>
<CopyButton label={text.saveCode.copy} content={text.saveCode.toCopy(id, code)} />
<p><strong>{text.saveCode.warning}</strong></p>
<label>
  <input type="checkbox" bind:checked={written} />
  {text.saveCode.confirm}
</label>
{#if failure}<p role="alert" class="error">{failure}</p>{/if}
<button type="button" class="button primary" disabled={!written} onclick={confirm}>
  {text.saveCode.next}
</button>

<style>
  dl {
    margin: 1.5rem 0 1rem;
  }

  dt {
    margin-top: 1.5rem;
    font-weight: 650;
  }

  dd {
    margin: 0;
  }

  mark {
    padding: 0.1em 0.3em;
    background: var(--marker);
    color: var(--on-marker);
    font-weight: 600;
    letter-spacing: 0.06em;
  }

  .id,
  .code {
    margin: 0.5rem 0;
    font-size: 1.65rem;
    line-height: 1.3;
  }

  .code {
    display: grid;
    grid-template-columns: repeat(3, max-content);
    row-gap: 0.35rem;
  }

  p {
    margin: 1.5rem 0;
  }

  label {
    display: flex;
    gap: 0.75rem;
    align-items: start;
    margin: 1.5rem 0;
  }

  input {
    flex: none;
    width: 1.5rem;
    height: 1.5rem;
    margin: 0;
    accent-color: var(--action);
  }
</style>
