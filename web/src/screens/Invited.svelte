<script lang="ts">
  import { messageFor, text } from '../lib/messages.ts';
  import { isGone, type Invitation, type Session } from '../lib/session.svelte.ts';
  import AndroidApp from '../parts/AndroidApp.svelte';
  import Title from '../parts/Title.svelte';

  let { session, invitation }: { session: Session; invitation: Invitation } = $props();
</script>

{#if invitation.state === 'opening'}
  <Title text={text.invited.opening} tab={text.invited.tab} />
{:else if invitation.state === 'open'}
  <Title text={text.invited.title(invitation.from.name)} tab={text.invited.tab} />
  {#if !session.account}<p>{text.invited.signUpFirst}</p>{/if}
  <p class="soft">{text.invited.id(invitation.from.name)} : <strong>{invitation.from.id}</strong></p>
  {#if invitation.error}<p role="alert" class="error">{messageFor(invitation.error, 'other')}</p>{/if}
  <p class="actions">
    {#if session.account}
      <button
        type="button"
        class="button primary"
        aria-disabled={session.accepting}
        onclick={() => session.accept()}
      >
        {session.accepting ? text.invited.accepting : text.invited.accept}
      </button>
      <button type="button" class="button" onclick={() => session.refuse()}>
        {text.invited.refuse}
      </button>
    {:else}
      <a class="button primary" href="#inscription">{text.welcome.signUp}</a>
      <a class="button" href="#connexion">{text.welcome.login}</a>
    {/if}
  </p>
  {#if !session.account}<AndroidApp friend={invitation.from.name} />{/if}
{:else}
  <Title text={text.invited.failed} tab={text.invited.tab} />
  <p role="alert">{messageFor(invitation.error, 'other')}</p>
  <p class="actions">
    {#if !isGone(invitation.error)}
      <button type="button" class="button primary" onclick={() => session.openLink(invitation.secret)}>
        {text.invited.retry}
      </button>
    {/if}
    <button type="button" class="button" onclick={() => session.refuse()}>
      {text.invited.next}
    </button>
  </p>
{/if}
