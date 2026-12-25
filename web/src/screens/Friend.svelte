<script lang="ts">
  import { untrack } from 'svelte';
  import type { Conversation } from '../core/types.ts';
  import { nameOf } from '../lib/friends.ts';
  import { text } from '../lib/messages.ts';
  import type { Session } from '../lib/session.svelte.ts';
  import Confirm from '../parts/Confirm.svelte';
  import Duration from '../parts/Duration.svelte';
  import Field from '../parts/Field.svelte';
  import Form from '../parts/Form.svelte';
  import Title from '../parts/Title.svelte';

  let { session, conversation }: { session: Session; conversation: Conversation } = $props();

  const name = $derived(nameOf(conversation));
  const friends = $derived(conversation.status === 'friends');
  const removal = $derived(friends ? text.friend.remove(name) : text.friend.erase(name));
  let nickname = $state(untrack(() => conversation.nickname ?? ''));

  const HOUR = 3_600;
  /** À part : chaque nouveauté remplace `conversation`, et déferait un choix en cours. */
  const known = $derived(conversation.lasts);
  let lasts = $state(untrack(() => known));
  // L'ami, ou un autre appareil, vient de le changer.
  $effect(() => {
    lasts = known;
  });

  async function changeTimer() {
    await session.setTimer(conversation.id, lasts);
    session.openConversation(conversation.id);
  }

  const rename = () => session.setNickname(conversation.id, nickname.trim() || null);
</script>

<a href="#discussion/{conversation.id}">{text.back}</a>
<Title text={name} tab={text.friend.tab} />
<dl>
  {#if conversation.nickname}
    <dt>{text.friend.name}</dt>
    <dd>{conversation.name}</dd>
  {/if}
  <dt>{text.friend.id}</dt>
  <dd>{conversation.friend}</dd>
</dl>

<Form
  {session}
  submit={rename}
  screen="other"
  button={text.friend.save}
  busyButton={text.friend.save}
  look="small"
>
  {#snippet children(errors)}
    <Field
      label={text.friend.nickname}
      hint={text.friend.nicknameHint}
      error={errors.name}
      autocomplete="off"
      bind:value={nickname}
    />
  {/snippet}
</Form>

{#if friends}
  <section>
    <Duration
      label={text.friend.timer}
      hint={text.friend.timerHint(name)}
      none={text.friend.noTimer}
      choices={[HOUR, 24 * HOUR, 7 * 24 * HOUR, 30 * 24 * HOUR]}
      bind:value={lasts}
    />
    {#if lasts !== known}
      <button type="button" class="button small" onclick={changeTimer}>{text.friend.timerSave}</button>
    {/if}
  </section>
  <section>
    <h2>{text.friend.code}</h2>
    <p class="digits">
      {#each conversation.verificationCode.split(' ') as group, index (index)}
        <span>{group}</span>{' '}
      {/each}
    </p>
    <p class="soft">{text.friend.codeUse(name)}</p>
  </section>
{/if}

<Confirm
  {...removal}
  cancel={text.friend.cancel}
  danger
  onconfirm={() => session.removeFriend(conversation.id)}
/>

<style>
  dl {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: 0.25rem 1rem;
    margin: 0;
  }

  dt {
    color: var(--ink-soft);
  }

  dd {
    margin: 0;
    font-weight: 650;
  }

  section {
    margin: 2.5rem 0;
  }

  /* Autant par ligne sur tous les écrans : on les compare côte à côte. */
  .digits {
    display: grid;
    grid-template-columns: repeat(3, max-content);
    gap: 0.25rem 1.5rem;
    margin: 0.75rem 0;
    font-size: 1.3rem;
    font-variant-numeric: tabular-nums;
    letter-spacing: 0.04em;
  }
</style>
