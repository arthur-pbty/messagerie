<script lang="ts">
  import { text } from '../lib/messages.ts';
  import type { Session } from '../lib/session.svelte.ts';
  import PasswordForm from '../parts/PasswordForm.svelte';
  import Title from '../parts/Title.svelte';

  let { session }: { session: Session } = $props();
</script>

<a href="#compte">{text.back}</a>
<Title text={text.renewCode.title} />
<p>{text.renewCode.intro}</p>
<PasswordForm
  {session}
  label={text.renewCode.password}
  button={text.renewCode.submit}
  busyButton={text.renewCode.busy}
  submit={(password) => session.renewCode(password)}
/>
