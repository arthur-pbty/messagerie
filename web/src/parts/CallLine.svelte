<script lang="ts">
  import type { CallEnd } from '../core/types.ts';
  import { callLine, text } from '../lib/messages.ts';
  import CallIcon from './CallIcon.svelte';

  /** Un appel passé, dans la discussion. */
  let {
    call,
    fromMe,
    oncall,
  }: {
    call: CallEnd;
    fromMe: boolean;
    /** Absent si on ne peut pas rappeler. */
    oncall?: ((video: boolean) => void) | undefined;
  } = $props();
</script>

<div class={{ missed: !fromMe && call.outcome === 'missed' }}>
  <CallIcon name={call.video ? 'video' : 'audio'} />
  <span class="said">{callLine(call, fromMe)}</span>
  {#if oncall && call.outcome !== 'answered'}
    <button type="button" onclick={() => oncall(call.video)}>{text.call.again}</button>
  {/if}
</div>

<style>
  div {
    display: flex;
    flex-wrap: wrap;
    gap: 0.25rem 0.6rem;
    align-items: center;
  }

  .missed {
    color: var(--red);
    font-weight: 600;
  }

  button {
    padding: 0.25rem;
    border: 0;
    background: none;
    color: var(--action);
    font: inherit;
    font-weight: 650;
    text-decoration: underline;
    cursor: pointer;
  }
</style>
