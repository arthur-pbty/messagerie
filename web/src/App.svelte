<script lang="ts">
  import { text } from './lib/messages.ts';
  import { codeOf, Session } from './lib/session.svelte.ts';
  import { putCaretBack } from './lib/dialogs.ts';
  import { setRinging, setUnread } from './lib/unread.ts';
  import Envelope from './parts/Envelope.svelte';
  import Ringing from './parts/Ringing.svelte';
  import Account from './screens/Account.svelte';
  import AddFriend from './screens/AddFriend.svelte';
  import Arrival from './screens/Arrival.svelte';
  import Call from './screens/Call.svelte';
  import Conversation from './screens/Conversation.svelte';
  import Conversations from './screens/Conversations.svelte';
  import DeleteAccount from './screens/DeleteAccount.svelte';
  import Elsewhere from './screens/Elsewhere.svelte';
  import Friend from './screens/Friend.svelte';
  import Invited from './screens/Invited.svelte';
  import Login from './screens/Login.svelte';
  import Recover from './screens/Recover.svelte';
  import RenewCode from './screens/RenewCode.svelte';
  import SaveCode from './screens/SaveCode.svelte';
  import Scheduled from './screens/Scheduled.svelte';
  import SignUp from './screens/SignUp.svelte';
  import Unavailable from './screens/Unavailable.svelte';
  import Welcome from './screens/Welcome.svelte';

  const session = new Session();
  setUnread(() => session.unread);
  setRinging(() => call?.stage === 'ringing');
  void session.open();

  function seen(): void {
    if (document.visibilityState === 'visible') void session.notify.seen().catch(codeOf);
  }
  seen();

  const call = $derived(session.calls.current);
  const caller = $derived(session.conversations.find(({ id }) => id === call?.conversation));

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
      if (conversation) {
        if (session.route.endsWith('/fiche')) return 'friend';
        return session.route.endsWith('/programmes') ? 'scheduled' : 'conversation';
      }
      if (session.route === '#ajouter') return 'addFriend';
      if (session.route === '#compte') return 'account';
      if (session.route === '#compte/code') return 'renewCode';
      if (session.route === '#compte/supprimer') return 'deleteAccount';
      return 'conversations';
    }
    if (session.route === '#inscription') return 'signUp';
    if (session.route === '#connexion') return 'login';
    if (session.route === '#connexion/telephone') return 'arrival';
    return 'welcome';
  });

  const inConversation = $derived(
    screen === 'conversation' || screen === 'friend' || screen === 'scheduled',
  );

  /** Sur un grand écran, la liste reste à côté de la discussion. */
  const beside = $derived(
    inConversation || (screen === 'conversations' && session.conversations.length > 0),
  );

  /** L'enveloppe est celle de la personne dont parle l'écran. */
  const owner = $derived.by(() => {
    if (inConversation) return conversation?.friend;
    if (screen === 'invited' && session.invitation?.state === 'open') {
      return session.invitation.from.id;
    }
    return session.account?.id;
  });
</script>

<svelte:window
  onclosecapture={putCaretBack}
  ononline={() => session.calls.networkBack()}
  onpagehide={() => session.calls.quit()}
  onhashchange={() => session.navigated()}
  onbeforeunload={(event) =>
    (session.outbox.items.length || session.calls.busy) && event.preventDefault()}
/>

<svelte:document onvisibilitychange={seen} />

<div class={{ beside }}>
  {#if call && caller}
    {#if call.stage === 'ringing'}<Ringing {call} conversation={caller} />
    {:else}
      {#key call}
        <Call {call} conversation={caller} ondismiss={() => session.calls.dismiss(call)} />
      {/key}
    {/if}
  {/if}
  <Envelope
    id={owner}
    mixing={session.busy || session.accepting || session.invitation?.state === 'opening'}
    size={screen === 'conversation'
      ? 'small'
      : beside
        ? 'list'
        : screen === 'opening' || screen === 'welcome' || screen === 'invited'
          ? 'open'
          : 'closed'}
  />
  <main>
    <p role="status" class={['notice', { hidden: !session.notice }]}>{session.notice}</p>
    {#if session.account?.unsaved}<p role="alert" class="notice">{text.unsaved}</p>{/if}
    {#if session.account?.recoveryInDoubt && (screen === 'conversations' || screen === 'account')}
      <p role="alert" class="notice">
        {text.recoveryInDoubt} <a href="#compte/code">{text.account.renewCode}</a>
      </p>
    {/if}
    {#if beside}
      <div class="panes">
        <div class={['pane', 'list', { covered: conversation }]}>
          <Conversations {session} open={conversation?.id} />
        </div>
        <div class={['pane', { covered: !conversation }]}>
          {#if !conversation}<p class="soft">{text.conversations.choose}</p>
          {:else}
            {#key `${conversation.id} ${screen}`}
              {#if screen === 'friend'}
                <div class="page"><Friend {session} {conversation} /></div>
              {:else if screen === 'scheduled'}
                <div class="page"><Scheduled {session} {conversation} /></div>
              {:else}<Conversation {session} {conversation} />{/if}
            {/key}
          {/if}
        </div>
      </div>
    {:else if screen === 'conversations'}<Conversations {session} />
    {:else if screen === 'welcome'}<Welcome />
    {:else if screen === 'signUp'}<SignUp {session} />
    {:else if screen === 'saveCode'}<SaveCode {session} />
    {:else if screen === 'login'}<Login {session} />
    {:else if screen === 'arrival'}<Arrival {session} />
    {:else if screen === 'recover'}<Recover {session} />
    {:else if screen === 'invited'}<Invited {session} invitation={session.invitation!} />
    {:else if screen === 'addFriend'}<AddFriend {session} />
    {:else if screen === 'account'}<Account {session} />
    {:else if screen === 'renewCode'}<RenewCode {session} />
    {:else if screen === 'deleteAccount'}<DeleteAccount {session} />
    {:else if screen === 'opening'}
      <!-- La seconde se compte depuis l'ouverture de la page. -->
      <p class="opening late" style:animation-delay="{1_000 - performance.now()}ms">
        {text.opening}
      </p>
    {:else if screen === 'elsewhere'}<Elsewhere {session} />
    {:else if screen === 'unavailable'}<Unavailable />
    {/if}
  </main>
</div>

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

  /* L'app remplit alors l'écran : la liste et la discussion défilent chacune
     de leur côté. */
  .beside,
  .beside main {
    display: flex;
    flex-direction: column;
  }

  .beside {
    height: 100dvh;
  }

  .beside main {
    flex: 1;
    box-sizing: border-box;
    width: 100%;
    max-width: none;
    min-height: 0;
    padding: 0;
  }

  .beside .notice:not(.hidden) {
    margin: 0.75rem 1.25rem;
  }

  .panes {
    display: grid;
    flex: 1;
    grid-template-columns: 100%;
    grid-template-rows: 100%;
    min-height: 0;
  }

  .pane {
    display: flex;
    flex-direction: column;
    min-width: 0;
    overflow-y: auto;
  }

  .list,
  .page {
    padding: 1.25rem 1.25rem 3rem;
  }

  .pane > p {
    margin: auto;
  }

  @media (max-width: 49.99rem) {
    .covered {
      display: none;
    }
  }

  @media (min-width: 50rem) {
    .panes {
      grid-template-columns: minmax(18rem, 24rem) 1fr;
    }

    .list {
      border-right: 1px solid var(--line);
    }

    .page {
      box-sizing: border-box;
      width: 100%;
      max-width: 30rem;
      margin: 0 auto;
    }
  }
</style>
