<script lang="ts">
  import { text } from '../lib/messages.ts';
  import type { Session } from '../lib/session.svelte.ts';
  import PasswordForm from '../parts/PasswordForm.svelte';
  import Title from '../parts/Title.svelte';

  let { session }: { session: Session } = $props();
</script>

<a href="#compte">{text.back}</a>
<Title text={text.deleteAccount.title} />
<p>{text.deleteAccount.warning}</p>
<PasswordForm
  {session}
  label={text.deleteAccount.password}
  button={text.deleteAccount.submit}
  busyButton={text.deleteAccount.busy}
  look="danger"
  submit={(password) => session.deleteAccount(password)}
/>
