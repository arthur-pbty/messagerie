<script lang="ts">
  import { untrack } from 'svelte';
  import { offerToSave } from '../lib/credentials.ts';
  import { text } from '../lib/messages.ts';
  import type { Session } from '../lib/session.svelte.ts';
  import Field from '../parts/Field.svelte';
  import Form from '../parts/Form.svelte';
  import Title from '../parts/Title.svelte';

  let { session }: { session: Session } = $props();

  // Depuis un appareil connecté, on ne change que son propre mot de passe.
  const connectedId = untrack(() => session.account?.id);

  let id = $state(connectedId ?? '');
  let code = $state('');
  let password = $state('');

  async function submit() {
    await session.recover(id, code, password);
    offerToSave(session.account!.id, session.account!.name, password);
  }
</script>

<a href={connectedId ? '#accueil' : '#connexion'}>{text.back}</a>
<Title text={connectedId ? text.recover.titleChange : text.recover.titleForgotten} />
<p>{text.recover.intro}</p>
<Form
  {session}
  {submit}
  screen="recover"
  button={text.recover.submit}
  busyButton={text.recover.busy}
>
  {#snippet children(errors)}
    <Field
      label={text.recover.id}
      error={errors.id}
      autocomplete="username"
      autocapitalize="characters"
      readonly={connectedId !== undefined}
      bind:value={id}
    />
    <Field
      label={text.recover.code}
      hint={text.recover.codeHint}
      error={errors.code}
      autocomplete="off"
      autocapitalize="characters"
      bind:value={code}
    />
    <Field
      secret
      label={text.recover.password}
      hint={text.recover.passwordHint}
      error={errors.password}
      autocomplete="new-password"
      bind:value={password}
    />
  {/snippet}
</Form>
