<script lang="ts" module>
  export type FieldErrors = Partial<Record<'name' | 'id' | 'code' | 'password', string>>;

  function fieldOf(code: string, screen: ErrorScreen): keyof FieldErrors | undefined {
    if (code === 'invalid_credentials' && screen === 'password') return 'password';
    if (code === 'invalid_name') return 'name';
    if (code === 'invalid_account_id') return 'id';
    if (code === 'invalid_recovery_code') return 'code';
    return code.startsWith('password_') ? 'password' : undefined;
  }
</script>

<script lang="ts">
  import { tick, type Snippet } from 'svelte';
  import { messageFor, type ErrorScreen } from '../lib/messages.ts';
  import { codeOf, type Session } from '../lib/session.svelte.ts';

  let {
    session,
    screen,
    button,
    busyButton,
    look = 'primary',
    submit,
    children,
  }: {
    session: Session;
    screen: ErrorScreen;
    button: string;
    busyButton: string;
    look?: 'primary' | 'small' | 'danger';
    submit: () => Promise<void>;
    children: Snippet<[FieldErrors]>;
  } = $props();

  let form: HTMLFormElement;
  let errors = $state<FieldErrors>({});
  let failure = $state('');

  async function onsubmit(event: SubmitEvent) {
    event.preventDefault();
    if (session.busy) return;
    session.busy = true;
    errors = {};
    failure = '';
    try {
      await submit();
    } catch (error) {
      const code = codeOf(error);
      const field = fieldOf(code, screen);
      if (field) errors = { [field]: messageFor(code, screen) };
      else failure = messageFor(code, screen);
      await tick();
      form?.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus();
    } finally {
      session.busy = false;
    }
  }
</script>

<form {onsubmit} novalidate bind:this={form}>
  {@render children(errors)}
  {#if failure}<p role="alert" class="error">{failure}</p>{/if}
  <button class={['button', look]} aria-disabled={session.busy}>
    {session.busy ? busyButton : button}
  </button>
</form>
