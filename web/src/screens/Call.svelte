<script lang="ts">
  import { untrack } from 'svelte';
  import type { Attachment } from 'svelte/attachments';
  import type { Conversation } from '../core/types.ts';
  import type { Call } from '../lib/call.svelte.ts';
  import { closing } from '../lib/dialogs.ts';
  import { nameOf } from '../lib/friends.ts';
  import { draw, HEIGHT, tiles, WIDTH } from '../lib/lining.ts';
  import { clock, text } from '../lib/messages.ts';
  import { silence } from '../lib/playing.ts';
  import { ring } from '../lib/ringtone.ts';
  import CallBar from '../parts/CallBar.svelte';
  import CallIcon from '../parts/CallIcon.svelte';

  /** Un appel, de « Appeler » jusqu'à la fin. */
  let {
    call,
    conversation,
    ondismiss,
  }: { call: Call; conversation: Conversation; ondismiss: () => void } = $props();

  const words = text.call;
  const name = $derived(nameOf(conversation));
  const over = $derived(call.stage === 'over');
  const pictured = $derived(call.friend.camera && call.stage === 'talking');
  /** L'écran laisse la place à une ligne, pour écrire pendant l'appel. */
  let folded = $state(false);

  let now = $state(Date.now() / 1_000);
  $effect(() => {
    if (call.since === null || over) return;
    now = Date.now() / 1_000;
    const timer = setInterval(() => (now = Date.now() / 1_000), 250);
    return () => clearInterval(timer);
  });
  const time = $derived(call.since === null ? '' : clock(Math.max(0, now - call.since)));

  const status = $derived(
    call.reason !== null
      ? words.over(call.reason, name)
      : call.stage === 'talking' || call.stage === 'ringing'
        ? ''
        : words.stage[call.stage as 'calling'],
  );
  const problem = $derived.by(() => {
    if (!call.problem) return '';
    return call.problem === 'camera' ? words.noCamera : text.voice.problem[call.problem];
  });

  /** Repliée en une ligne : la phrase la plus utile. */
  const told = $derived(over && call.since === null && problem ? problem : status || time);

  silence();
  $effect(() => {
    if (call.stage === 'calling') return ring('outgoing');
  });

  /** L'écran ne se met pas en veille. */
  $effect(() => {
    if (over) return;
    let lock: WakeLockSentinel | undefined;
    let ended = false;
    const hold = async () => {
      if (document.visibilityState !== 'visible') return;
      // Refusé quand la batterie est basse : l'appel continue quand même.
      lock = await navigator.wakeLock?.request('screen').catch(() => undefined);
      if (ended) void lock?.release();
    };
    void hold();
    document.addEventListener('visibilitychange', hold);
    return () => {
      ended = true;
      document.removeEventListener('visibilitychange', hold);
      void lock?.release();
    };
  });

  let cameras = $state(0);
  $effect(() => {
    if (!call.camera) return;
    void navigator.mediaDevices.enumerateDevices().then((devices) => {
      cameras = devices.filter(({ kind }) => kind === 'videoinput').length;
    });
  });

  const plays =
    (stream: MediaStream | null): Attachment<HTMLMediaElement> =>
    (element) => {
      element.srcObject = stream;
      // Interdit, ou interrompu par la suite de l'appel.
      element.play().catch(() => {});
      return () => (element.srcObject = null);
    };

  const show: Attachment<HTMLDialogElement> = (element) => element.showModal();

  function fold(event?: Event) {
    // Échap ne raccroche pas.
    event?.preventDefault();
    if (over) return ondismiss();
    folded = true;
    location.hash = `#discussion/${conversation.id}`;
  }

  const lining = $derived(draw(tiles(untrack(() => conversation.friend))));
</script>

<!-- svelte-ignore a11y_media_has_caption -->
<audio {@attach plays(call.remote)}></audio>

{#if folded}
  <CallBar {call} {name} {told} onopen={() => (folded = false)} onclose={ondismiss} />
  <p role="status" class="visually-hidden">{told === time ? '' : told}</p>
{:else}
  <dialog class={{ pictured }} aria-label={words.with(name)} oncancel={fold} {@attach show} out:closing|global>
    <div class="scene">
      {#if pictured}
        <!-- Le son vient d'ailleurs : il continue quand cet écran se replie. -->
        <video class="friend" muted playsinline aria-label={words.image(name)} {@attach plays(call.remote)}></video>
      {:else}
        <svg class="lining" width="100%" height="100%" aria-hidden="true">
          <pattern id="call-lining" x="50%" width={WIDTH} height={HEIGHT} patternUnits="userSpaceOnUse">
            <path d={lining} />
          </pattern>
          <rect width="100%" height="100%" fill="url(#call-lining)" />
        </svg>
      {/if}
      <div class="label">
        <!-- svelte-ignore a11y_autofocus -->
        <h2 tabindex="-1" autofocus>{name}</h2>
        <p role="status">{status}</p>
        {#if time && !over}<p role="timer">{time}</p>{/if}
        {#if !call.friend.micro && call.stage === 'talking'}<p>{words.muted(name)}</p>{/if}
        {#if problem}<p role="alert" class="error">{problem}</p>{/if}
      </div>
      {#if call.preview}
        <div class="self">
          <video
            class={{ mirrored: call.facing === 'user' }}
            muted
            playsinline
            aria-label={words.self}
            {@attach plays(call.preview)}
          ></video>
          {#if cameras > 1}
            <button type="button" aria-label={words.turn} onclick={() => call.switchCamera()}>
              <CallIcon name="turn" />
            </button>
          {/if}
        </div>
      {/if}
    </div>
    <div class="controls">
      {#if over}
        <button type="button" class="button primary" onclick={ondismiss}>{words.close}</button>
      {:else}
        <a href="#discussion/{conversation.id}" aria-label={words.fold} onclick={fold}>
          <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M2 3h12v8H7.5L4.5 13.6V11H2z" /></svg>
          <span aria-hidden="true">{words.short.fold}</span>
        </a>
        <button
          type="button"
          class={{ off: !call.micro }}
          aria-label={call.micro ? words.mute : words.unmute}
          onclick={() => call.toggleMicro()}
        >
          <CallIcon name="micro" crossed={!call.micro} />
          <span aria-hidden="true">{words.short.micro}</span>
        </button>
        <button
          type="button"
          class={{ off: !call.camera }}
          aria-label={call.camera ? words.cameraOff : words.cameraOn}
          onclick={() => call.toggleCamera()}
        >
          <CallIcon name="video" crossed={!call.camera} />
          <span aria-hidden="true">{words.short.camera}</span>
        </button>
        <button type="button" class="hang-up" onclick={() => call.hangUp()}>
          <CallIcon name="hangUp" />
          <span>{words.hangUp}</span>
        </button>
      {/if}
    </div>
  </dialog>
{/if}

<style>
  dialog {
    display: flex;
    box-sizing: border-box;
    position: fixed;
    inset: 0;
    flex-direction: column;
    width: 100%;
    max-width: none;
    height: 100dvh;
    max-height: none;
    margin: 0;
    padding: 0;
    border: 0;
    background: var(--paper);
    color: inherit;
  }

  .scene {
    display: grid;
    position: relative;
    flex: 1;
    place-items: center;
    min-width: 0;
    min-height: 0;
    overflow: hidden;
    background: var(--lining);
  }

  /* Autour de l'image, rien ne doit distraire. */
  .pictured .scene {
    background: #080c2b;
  }

  .lining {
    position: absolute;
    inset: 0;
  }

  .lining path {
    fill: none;
    stroke: var(--lining-lines);
    stroke-width: 1.7;
  }

  /* Le nom, comme sur l'étiquette d'un paquet. */
  .label {
    position: relative;
    box-sizing: border-box;
    min-width: min(16rem, 100% - 2.5rem);
    max-width: min(26rem, 100% - 2.5rem);
    padding: 1.25rem 1.75rem;
    border-radius: var(--corner);
    background: var(--paper);
    text-align: center;
  }

  h2 {
    font-size: clamp(1.6rem, 1.3rem + 1.4vw, 2.2rem);
    line-height: 1.15;
  }

  h2:focus {
    outline: none;
  }

  .label p {
    margin: 0.35rem 0 0;
  }

  /* Vide mais présent : sinon, la suite ne serait pas lue à voix haute. */
  .label p:empty {
    margin: 0;
  }

  [role='timer'] {
    font-size: 1.35rem;
    font-variant-numeric: tabular-nums;
  }

  .pictured .label {
    position: absolute;
    top: 0.75rem;
    left: 0.75rem;
    min-width: 0;
    max-width: min(20rem, 100% - 9.5rem);
    padding: 0.4rem 0.75rem;
    text-align: left;
  }

  .pictured h2 {
    font-size: 1.1rem;
  }

  .pictured .label p {
    margin-top: 0;
    font-size: 1rem;
  }

  .friend {
    position: absolute;
    width: 100%;
    height: 100%;
    object-fit: contain;
  }

  .self {
    position: absolute;
    top: 0.75rem;
    right: 0.75rem;
  }

  .self video {
    display: block;
    box-sizing: border-box;
    max-width: 7.5rem;
    max-height: 10rem;
    border: 2px solid var(--paper);
    border-radius: var(--corner);
    background: #080c2b;
  }

  .self button {
    display: grid;
    position: absolute;
    right: 0.25rem;
    bottom: 0.25rem;
    place-items: center;
    width: 2.75rem;
    height: 2.75rem;
    padding: 0;
    border: 0;
    border-radius: var(--corner);
    background: var(--paper);
    color: var(--action);
    cursor: pointer;
  }

  .mirrored {
    transform: scaleX(-1);
  }

  .controls {
    display: flex;
    flex: none;
    gap: 0.35rem;
    justify-content: center;
    padding: 0.6rem 0.5rem max(0.6rem, env(safe-area-inset-bottom));
  }

  .controls > a,
  .controls > button:not(.button) {
    display: flex;
    box-sizing: border-box;
    flex: 0 1 6rem;
    flex-direction: column;
    gap: 0.2rem;
    align-items: center;
    justify-content: center;
    min-width: 0;
    min-height: 3.6rem;
    padding: 0.4rem 0;
    border: 0;
    border-radius: var(--corner);
    background: none;
    color: var(--action);
    font: inherit;
    font-size: 0.8rem;
    font-weight: 650;
    line-height: 1.2;
    text-align: center;
    text-decoration: none;
    cursor: pointer;
  }

  .controls svg {
    width: 1.35rem;
    fill: none;
    stroke: currentcolor;
    stroke-width: 1.4;
    stroke-linejoin: round;
  }

  .controls > .off:not(.button) {
    background: var(--gum);
  }

  .controls > .hang-up:not(.button) {
    background: var(--red);
    color: var(--paper);
  }

  .controls .button {
    max-width: 16rem;
  }

  @media (min-width: 50rem) {
    .self video {
      max-width: 14rem;
      max-height: 14rem;
    }

    .pictured .label {
      max-width: 20rem;
    }
  }

  /* Un téléphone couché : les boutons à côté, pour laisser la hauteur à l'image. */
  @media (max-height: 30rem) and (orientation: landscape) {
    dialog {
      flex-direction: row;
    }

    .controls {
      flex-direction: column;
      gap: 0.2rem;
      width: 6rem;
      padding: 0.4rem 0.4rem;
      overflow-y: auto;
    }

    .controls > a,
    .controls > button:not(.button) {
      flex: 0 1 4rem;
      min-height: 3.2rem;
    }

    .controls .button {
      margin: auto 0;
      padding-inline: 0.25rem;
    }
  }
</style>
