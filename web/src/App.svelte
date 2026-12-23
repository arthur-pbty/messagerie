<script lang="ts">
  import { text } from './lib/messages.ts';
  import { Session } from './lib/session.svelte.ts';
  import Envelope from './parts/Envelope.svelte';
  import Elsewhere from './screens/Elsewhere.svelte';
  import Home from './screens/Home.svelte';
  import Login from './screens/Login.svelte';
  import Recover from './screens/Recover.svelte';
  import SaveCode from './screens/SaveCode.svelte';
  import SignUp from './screens/SignUp.svelte';
  import Unavailable from './screens/Unavailable.svelte';
  import Welcome from './screens/Welcome.svelte';

  const session = new Session();
  void session.open();

  const screen = $derived.by(() => {
    if (session.stage !== 'ready') return session.stage;
    if (session.account?.unconfirmedCode) return 'saveCode';
    if (session.route === '#recuperation') return 'recover';
    if (session.account) return 'home';
    if (session.route === '#inscription') return 'signUp';
    if (session.route === '#connexion') return 'login';
    return 'welcome';
  });
</script>

<svelte:window onhashchange={() => session.navigated()} />

<Envelope
  id={session.account?.id}
  mixing={session.busy}
  open={screen === 'opening' || screen === 'welcome' || screen === 'home'}
/>
<main>
  <p role="status" class={['notice', { hidden: !session.notice }]}>{session.notice}</p>
  {#if session.account?.unsaved}<p role="alert" class="notice">{text.unsaved}</p>{/if}
  {#if screen === 'welcome'}<Welcome />
  {:else if screen === 'signUp'}<SignUp {session} />
  {:else if screen === 'saveCode'}<SaveCode {session} />
  {:else if screen === 'login'}<Login {session} />
  {:else if screen === 'recover'}<Recover {session} />
  {:else if screen === 'home'}<Home {session} />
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
