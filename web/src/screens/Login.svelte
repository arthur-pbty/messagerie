<script lang="ts">
  import { offerToSave } from '../lib/credentials.ts';
  import { text } from '../lib/messages.ts';
  import type { Session } from '../lib/session.svelte.ts';
  import Field from '../parts/Field.svelte';
  import Form from '../parts/Form.svelte';
  import Title from '../parts/Title.svelte';

  let { session }: { session: Session } = $props();

  let id = $state('');
  let password = $state('');

  async function submit() {
    await session.login(id, password);
    offerToSave(session.account!.id, session.account!.name, password);
  }
</script>

<a href={session.invitation ? '#ami' : '#accueil'}>{text.back}</a>
<Title text={text.login.title} />
<Form {session} {submit} screen="login" button={text.login.submit} busyButton={text.login.busy}>
  {#snippet children(errors)}
    <Field
      label={text.login.id}
      hint={text.login.idHint}
      error={errors.id}
      autocomplete="username"
      autocapitalize="characters"
      bind:value={id}
    />
    <Field
      secret
      label={text.login.password}
      error={errors.password}
      autocomplete="current-password"
      bind:value={password}
    />
  {/snippet}
</Form>
<p><a href="#recuperation">{text.login.forgotten}</a></p>
<p><a href="#connexion/telephone">{text.login.byQrCode}</a></p>
