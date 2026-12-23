<script lang="ts">
  import { text } from './lib/messages.ts';
  import { Session } from './lib/session.svelte.ts';
  import Envelope from './parts/Envelope.svelte';
  import Account from './screens/Account.svelte';
  import AddFriend from './screens/AddFriend.svelte';
  import Conversations from './screens/Conversations.svelte';
  import DeleteAccount from './screens/DeleteAccount.svelte';
  import Elsewhere from './screens/Elsewhere.svelte';
  import Friend from './screens/Friend.svelte';
  import Invited from './screens/Invited.svelte';
  import Login from './screens/Login.svelte';
  import Recover from './screens/Recover.svelte';
  import RenewCode from './screens/RenewCode.svelte';
  import SaveCode from './screens/SaveCode.svelte';
  import SignUp from './screens/SignUp.svelte';
  import Unavailable from './screens/Unavailable.svelte';
  import Welcome from './screens/Welcome.svelte';

  const session = new Session();
  void session.open();

  const conversation = $derived.by(() => {
    const id = /^#discussion\/([^/]+)/.exec(session.route)?.[1];
    return session.conversations.find((one) => one.id === id);
  });

  const screen = $derived.by(() => {
    if (session.stage !== 'ready') return session.stage;
    if (session.account?.unconfirmedCode) return 'saveCode';
    if (session.route === '#recuperation') return 'recover';
    if (session.route === '#ami' && session.invitation) return 'invited';
    if (session.account) {
      if (conversation) return 'friend';
      if (session.route === '#ajouter') return 'addFriend';
      if (session.route === '#compte') return 'account';
      if (session.route === '#compte/code') return 'renewCode';
      if (session.route === '#compte/supprimer') return 'deleteAccount';
      return 'conversations';
    }
    if (session.route === '#inscription') return 'signUp';
    if (session.route === '#connexion') return 'login';
    return 'welcome';
  });

  /** L'enveloppe est celle de la personne dont parle l'écran. */
  const owner = $derived.by(() => {
    if (screen === 'friend') return conversation?.friend;
    if (screen === 'invited' && session.invitation?.state === 'open') {
      return session.invitation.from.id;
    }
    return session.account?.id;
  });
</script>

<svelte:window onhashchange={() => session.navigated()} />

<Envelope
  id={owner}
  mixing={session.busy || session.accepting || session.invitation?.state === 'opening'}
  open={screen === 'opening' || screen === 'welcome' || screen === 'invited'}
/>
<main>
  <p role="status" class={['notice', { hidden: !session.notice }]}>{session.notice}</p>
  {#if session.account?.unsaved}<p role="alert" class="notice">{text.unsaved}</p>{/if}
  {#if session.account?.recoveryInDoubt && (screen === 'conversations' || screen === 'account')}
    <p role="alert" class="notice">
      {text.recoveryInDoubt} <a href="#compte/code">{text.account.renewCode}</a>
    </p>
  {/if}
  {#if screen === 'welcome'}<Welcome />
  {:else if screen === 'signUp'}<SignUp {session} />
  {:else if screen === 'saveCode'}<SaveCode {session} />
  {:else if screen === 'login'}<Login {session} />
  {:else if screen === 'recover'}<Recover {session} />
  {:else if screen === 'invited'}<Invited {session} invitation={session.invitation!} />
  {:else if screen === 'conversations'}<Conversations {session} />
  {:else if screen === 'addFriend'}<AddFriend {session} />
  {:else if screen === 'friend'}
    {#key conversation!.id}<Friend {session} conversation={conversation!} />{/key}
  {:else if screen === 'account'}<Account {session} />
  {:else if screen === 'renewCode'}<RenewCode {session} />
  {:else if screen === 'deleteAccount'}<DeleteAccount {session} />
  {:else if screen === 'elsewhere'}<Elsewhere {session} />
  {:else if screen === 'unavailable'}<Unavailable />
  {/if}
</main>

<style>
  main {
    max-width: 27rem;
    margin: 0 auto;
    padding: 1.25rem 1.25rem 4rem;
  }

  .notice {
    margin: 0 0 1.25rem;
    padding: 0.75rem 1rem;
    border-radius: var(--corner);
    background: var(--gum);
    font-weight: 600;
  }

  .hidden {
    margin: 0;
    padding: 0;
  }
</style>
