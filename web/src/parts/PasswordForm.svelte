<script lang="ts">
  import type { ComponentProps } from 'svelte';
  import type { Session } from '../lib/session.svelte.ts';
  import Field from './Field.svelte';
  import Form from './Form.svelte';

  /** Redemande le mot de passe avant une action importante. */
  let {
    session,
    label,
    submit,
    ...form
  }: {
    session: Session;
    label: string;
    submit: (password: string) => Promise<void>;
  } & Pick<ComponentProps<typeof Form>, 'button' | 'busyButton' | 'look'> = $props();

  let password = $state('');
</script>

<Form {session} {...form} screen="password" submit={() => submit(password)}>
  {#snippet children(errors)}
    <!-- Pour les gestionnaires de mots de passe, qui cherchent un ID. -->
    <input
      class="visually-hidden"
      autocomplete="username"
      aria-hidden="true"
      tabindex="-1"
      readonly
      value={session.account?.id}
    />
    <Field
      secret
      {label}
      error={errors.password}
      autocomplete="current-password"
      bind:value={password}
    />
  {/snippet}
</Form>
