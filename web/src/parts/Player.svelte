<script lang="ts" module>
  /** La même pour tous les messages vocaux. */
  const chosen = $state({ speed: 1 });
  const SPEEDS = [1, 1.5, 2];
</script>

<script lang="ts">
  import { tick, untrack } from 'svelte';
  import type { Attachment, Details } from '../core/types.ts';
  import { Shelved, whenSeen, type Files } from '../lib/files.svelte.ts';
  import { clock, downloadFailure, text } from '../lib/messages.ts';
  import type { Outgoing } from '../lib/outbox.svelte.ts';
  import { playAlone } from '../lib/playing.ts';
  import Bars from './Bars.svelte';
  import Transfer from './Transfer.svelte';

  /** Un message vocal. */
  let {
    file,
    files,
    outgoing,
    oncancel,
    onbroken,
  }: {
    file: Attachment & Extract<Details, { kind: 'voice' }>;
    files: Files;
    /** Encore en train de partir. */
    outgoing: Outgoing | undefined;
    oncancel: () => void;
    /** Ce navigateur ne sait pas le lire. */
    onbroken: () => void;
  } = $props();

  const shelved = untrack(() => new Shelved(files, file));
  let audio = $state<HTMLAudioElement>();
  let paused = $state(true);
  let position = $state(0);
  const length = $derived(Math.max(1, file.seconds));
  /** Une barre à la fois. */
  const step = $derived(Math.max(0.1, length / 48));

  async function toggle() {
    if (!paused) return audio!.pause();
    if (!shelved.url) await shelved.load();
    await tick();
    if (!audio) return;
    audio.currentTime = position;
    // Refusé par le navigateur : un second toucher marchera.
    await audio.play().catch(() => {});
  }

  function moved(event: Event & { currentTarget: HTMLInputElement }) {
    position = event.currentTarget.valueAsNumber;
    if (audio) audio.currentTime = position;
  }

  $effect(() => {
    if (audio) audio.playbackRate = chosen.speed;
  });

  // Retiré de la page, un son continuerait.
  $effect(() => {
    const element = audio;
    return () => element?.pause();
  });
</script>

<!-- Le temps qui passe n'est pas une nouvelle à annoncer. -->
<div class="player" aria-live="off" {@attach outgoing ? null : whenSeen(shelved)}>
  <span class="visually-hidden">{text.message.voice}</span>
  {#if !outgoing}
    <button
      type="button"
      class="play"
      aria-label={paused ? text.voice.play : text.voice.pause}
      onclick={toggle}
    >
      <svg viewBox="0 0 16 16" aria-hidden="true">
        <path d={paused ? 'M4 2v12l10-6z' : 'M3.5 2h3v12h-3zM9.5 2h3v12h-3z'} />
      </svg>
    </button>
  {/if}
  <div class="sound">
    <Bars bars={file.bars} done={position ? position / length : 1} />
    {#if !outgoing}
      <input
        type="range"
        min="0"
        max={length}
        {step}
        aria-label={text.voice.seek}
        aria-valuetext={text.voice.position(clock(position), clock(file.seconds))}
        value={position}
        oninput={moved}
      />
    {/if}
  </div>
  <div class="below">
    <span>{clock(position || file.seconds)}</span>
    {#if outgoing && !outgoing.failure}
      <Transfer progress={outgoing.progress} {oncancel} />
    {/if}
  </div>
  {#if !outgoing}
    <button
      type="button"
      class="speed"
      aria-label={text.voice.speed(chosen.speed)}
      onclick={() => (chosen.speed = SPEEDS[(SPEEDS.indexOf(chosen.speed) + 1) % SPEEDS.length]!)}
    >
      {chosen.speed.toLocaleString('fr')}×
    </button>
  {/if}
  {#if shelved.url}
    <audio
      src={shelved.url}
      bind:this={audio}
      onplay={({ currentTarget }) => {
        paused = false;
        playAlone(currentTarget);
      }}
      onpause={() => (paused = true)}
      ontimeupdate={({ currentTarget }) => {
        if (!paused) position = Math.min(length, currentTarget.currentTime);
      }}
      onended={() => (position = 0)}
      onerror={onbroken}
    ></audio>
  {/if}
</div>
{#if shelved.failure}<p>{downloadFailure(shelved.failure)}</p>{/if}

<style>
  .player {
    display: grid;
    grid-template-columns: 2.75rem minmax(0, 12rem) 2.75rem;
    gap: 0 0.25rem;
    align-items: center;
    padding-top: 0.25rem;
  }

  .sound {
    position: relative;
    grid-area: 1 / 2;
    min-width: 0;
  }

  /* Les barres sont le curseur. */
  input {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    margin: 0;
    background: none;
    color: inherit;
    appearance: none;
    cursor: pointer;
  }

  input::-webkit-slider-thumb {
    width: 3px;
    height: 2rem;
    border: 0;
    border-radius: 0;
    background: currentcolor;
    appearance: none;
  }

  input::-moz-range-thumb {
    width: 3px;
    height: 2rem;
    border: 0;
    border-radius: 0;
    background: currentcolor;
  }

  .below {
    display: flex;
    grid-area: 2 / 2 / auto / -1;
    gap: 0.75rem;
    align-items: center;
    /* La même hauteur, avec ou sans « Annuler ». */
    min-height: 2rem;
    font-size: 0.95rem;
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }

  .play {
    grid-area: 1 / 1;
  }

  button {
    display: grid;
    place-items: center;
    width: 2.75rem;
    height: 2.75rem;
    padding: 0;
    border: 0;
    border-radius: var(--corner);
    background: none;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }

  .speed {
    grid-area: 1 / 3;
    font-variant-numeric: tabular-nums;
  }

  button:focus-visible,
  input:focus-visible {
    outline-color: currentcolor;
    outline-offset: -2px;
  }

  svg {
    width: 1.4rem;
    fill: currentcolor;
  }

  p {
    margin: 0 0 0.3rem;
    font-weight: 600;
  }
</style>
