<script lang="ts">
  import { tick } from 'svelte';
  import { offerToSave } from '../lib/credentials.ts';
  import { text } from '../lib/messages.ts';
  import type { Session } from '../lib/session.svelte.ts';
  import Field from '../parts/Field.svelte';
  import Form from '../parts/Form.svelte';
  import Title from '../parts/Title.svelte';

  let { session }: { session: Session } = $props();

  let name = $state('');
  let password = $state('');
  let id = $state('');

  async function submit() {
    const account = await session.register(name, password);
    id = account.id;
    await tick();
    offerToSave(account.id, account.name, password);
    session.enter(account);
  }
</script>

<a href={session.invitation ? '#ami' : '#accueil'}>{text.back}</a>
<Title text={text.signUp.title} />
<Form
  {session}
  {submit}
  screen="other"
  button={text.signUp.submit}
  busyButton={text.signUp.busy}
>
  {#snippet children(errors)}
    <Field
      label={text.signUp.name}
      hint={text.signUp.nameHint}
      error={errors.name}
      autocomplete="nickname"
      bind:value={name}
    />
    <!-- Pour les gestionnaires de mots de passe : c'est l'ID qui compte, pas le nom. -->
    <input
      class="visually-hidden"
      autocomplete="username"
      aria-hidden="true"
      tabindex="-1"
      readonly
      value={id}
    />
    <Field
      secret
      label={text.signUp.password}
      hint={text.signUp.passwordHint}
      error={errors.password}
      autocomplete="new-password"
      bind:value={password}
    />
  {/snippet}
</Form>
