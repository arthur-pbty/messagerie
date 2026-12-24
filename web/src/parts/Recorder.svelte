<script lang="ts">
  import type { Prepared } from '../core/types.ts';
  import { clock, text } from '../lib/messages.ts';
  import { silence } from '../lib/playing.ts';
  import type { MicrophoneProblem } from '../lib/media.ts';
  import { Recorder } from '../lib/recorder.svelte.ts';
  import Bars from './Bars.svelte';

  /** L'enregistrement d'un message vocal, de l'ouverture du micro à l'envoi. */
  let {
    onsend,
    oncancel,
    onleave,
  }: {
    onsend: (voice: Prepared) => void;
    oncancel: (problem?: MicrophoneProblem) => void;
    /** La personne a changé d'écran sans rien décider. */
    onleave: (voice: Prepared) => void;
  } = $props();

  /** Une touche gardée enfoncée enverrait aussitôt un message vide. */
  const SHORTEST_SECONDS = 0.5;

  const recorder = new Recorder();
  silence();
  recorder.start().catch((problem: MicrophoneProblem) => oncancel(problem));
  /** Envoyé ou annulé : un second appui ne compte pas. */
  let decided = false;
  $effect(() => () => {
    if (!decided && recorder.seconds >= SHORTEST_SECONDS) recorder.stop().then(onleave, () => {});
    else recorder.cancel();
  });

  const focus = (element: HTMLElement) => element.focus({ preventScroll: true });

  async function send() {
    if (decided || recorder.seconds < SHORTEST_SECONDS) return;
    decided = true;
    await recorder.stop().then(onsend, oncancel);
  }

  function cancel() {
    decided = true;
    oncancel();
  }
</script>

<svelte:window onbeforeunload={(event) => event.preventDefault()} />

<div class="recorder">
  <button type="button" class="cancel" onclick={cancel}>{text.voice.cancel}</button>
  <p role="status" class="visually-hidden">{recorder.started ? text.voice.recording : ''}</p>
  <div class="heard"><Bars bars={recorder.bars} /></div>
  <span role="timer" class={{ live: recorder.started && !recorder.full }}>
    {clock(recorder.seconds)}
  </span>
  <!-- Sans cela, toucher le bouton refermerait le clavier. -->
  <button type="button" class="button primary" onclick={send} {@attach focus}>
    {text.conversation.send}
  </button>
  {#if recorder.full}<p role="alert">{text.voice.longest}</p>{/if}
</div>

<style>
  .recorder {
    display: flex;
    flex-wrap: wrap;
    gap: 0.6rem;
    align-items: center;
  }

  .cancel {
    padding: 0.7rem 0.25rem;
    border: 0;
    background: none;
    color: var(--action);
    font: inherit;
    text-decoration: underline;
    cursor: pointer;
  }

  .heard {
    flex: 1;
    min-width: 0;
  }

  [role='timer'] {
    display: flex;
    gap: 0.4rem;
    align-items: center;
    font-variant-numeric: tabular-nums;
  }

  /* Le micro est ouvert. */
  .live::before {
    width: 0.7rem;
    height: 0.7rem;
    border-radius: 50%;
    background: var(--red);
    content: '';
  }

  .button {
    width: auto;
  }

  [role='alert'] {
    order: -1;
    width: 100%;
    margin: 0;
  }
</style>
