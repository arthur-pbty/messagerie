<script lang="ts">
  import type { HTMLInputAttributes } from 'svelte/elements';
  import { text } from '../lib/messages.ts';

  let {
    label,
    hint,
    error,
    secret = false,
    value = $bindable(''),
    ...attributes
  }: {
    label: string;
    hint?: string;
    error?: string | undefined;
    /** Mot de passe : caché, avec un bouton pour le relire. */
    secret?: boolean;
    value?: string;
  } & HTMLInputAttributes = $props();

  const id = $props.id();
  let visible = $state(false);
  const toggle = $derived(visible ? text.hidePassword : text.showPassword);
  const descriptions = $derived([error && `${id}-error`, hint && `${id}-hint`].filter(Boolean));
</script>

<div class="field">
  <label for={id}>{label}</label>
  {#if hint}<p id="{id}-hint" class="soft">{hint}</p>{/if}
  <div class="line">
    <input
      {id}
      type={secret && !visible ? 'password' : 'text'}
      aria-invalid={Boolean(error)}
      aria-describedby={descriptions.join(' ') || undefined}
      spellcheck="false"
      autocapitalize={secret ? 'none' : undefined}
      autocorrect={secret ? 'off' : undefined}
      bind:value
      {...attributes}
    />
    {#if secret}
      <button type="button" aria-label={toggle.name} onclick={() => (visible = !visible)}>
        {toggle.label}
      </button>
    {/if}
  </div>
  {#if error}<p id="{id}-error" class="error">{error}</p>{/if}
</div>

<style>
  .field {
    margin: 1.5rem 0;
  }

  label {
    font-weight: 650;
  }

  p {
    margin: 0.1rem 0 0;
  }

  .line {
    display: flex;
    margin-top: 0.4rem;
    border: 2px solid var(--line);
    border-radius: var(--corner);
  }

  .line:has(input:focus-visible) {
    outline: 3px solid var(--action);
    outline-offset: 2px;
  }

  .line:has(input:read-only) {
    border-color: transparent;
    background: var(--gum);
  }

  .line:has([aria-invalid='true']) {
    border-color: var(--red);
  }

  input {
    flex: 1;
    min-width: 0;
    padding: 0.7rem 0.8rem;
    border: 0;
    border-radius: 2px;
    background: none;
    color: inherit;
    font: inherit;
  }

  input:focus-visible {
    outline: none;
  }

  button {
    padding: 0 0.9rem;
    border: 0;
    border-radius: 2px;
    background: none;
    color: var(--action);
    font: inherit;
    cursor: pointer;
  }

  .error {
    margin-top: 0.4rem;
  }
</style>
