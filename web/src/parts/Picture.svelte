<script lang="ts">
  import type { Attachment as Attach } from 'svelte/attachments';
  import { untrack } from 'svelte';
  import type { Attachment, Details } from '../core/types.ts';
  import { Shelved, type Files } from '../lib/files.svelte.ts';
  import { downloadFailure, sizeOf, text } from '../lib/messages.ts';
  import type { Outgoing } from '../lib/outbox.svelte.ts';
  import { previewUrl } from '../lib/pictures.ts';
  import Transfer from './Transfer.svelte';

  /** Une photo ou une vidéo, à sa taille avant même d'être là. */
  let {
    file,
    files,
    outgoing,
    onopen,
    oncancel,
    onbroken,
  }: {
    file: Attachment & Extract<Details, { kind: 'image' | 'video' }>;
    files: Files;
    /** Encore en train de partir. */
    outgoing: Outgoing | undefined;
    onopen: () => void;
    oncancel: () => void;
    /** Ce navigateur ne sait pas la montrer. */
    onbroken: () => void;
  } = $props();

  /** Au-delà, la personne décide. */
  const LARGEST_UNASKED = 10 * 1024 * 1024;
  const REM = 16;
  /** En `rem`. */
  const [WIDEST, TALLEST, NARROWEST] = [20, 22, 7];
  /** Un trait de 2 000 × 20 reste assez haut pour être touché. */
  const [THINNEST, FLATTEST] = [0.5, 2.5];

  const shelved = untrack(() => new Shelved(files, file));
  const { url, progress, failure } = $derived(shelved);
  const unasked = $derived(file.kind === 'image' && file.size <= LARGEST_UNASKED);

  const ratio = $derived(Math.max(THINNEST, Math.min(FLATTEST, file.width / file.height)));
  const width = $derived(
    Math.max(NARROWEST, Math.min(WIDEST, TALLEST * ratio, file.width / REM)),
  );
  const tiny = $derived(file.width < NARROWEST * REM);

  /** La personne l'a demandée : le clavier suit ce qui remplace le bouton. */
  let asked = $state(false);
  let cancelled = $state(false);
  const focus: Attach<HTMLElement> = (element) => {
    if (untrack(() => asked)) element.focus({ preventScroll: true });
  };

  function ask() {
    asked = true;
    cancelled = false;
    void shelved.load();
  }

  function cancel() {
    asked = cancelled = true;
    shelved.cancel();
  }

  /** Rien n'est téléchargé pour un message qu'on ne regarde pas. */
  const whenSeen: Attach = (element) => {
    if (untrack(() => outgoing || !unasked)) return () => shelved.cancel();
    const observer = new IntersectionObserver((seen) => {
      if (!seen.some(({ isIntersecting }) => isIntersecting)) return;
      observer.disconnect();
      void shelved.load();
    });
    observer.observe(element);
    return () => {
      observer.disconnect();
      shelved.cancel();
    };
  };
</script>

<div
  class={['picture', { tiny }]}
  style:width="{width}rem"
  style:aspect-ratio={ratio}
  {@attach whenSeen}
>
  {#if file.preview && !(url && file.kind === 'image')}
    <img class="preview" src={previewUrl(file.preview)} alt="" />
  {/if}
  {#if outgoing}
    {#if !outgoing.failure}
      <p class="over"><Transfer progress={outgoing.progress} {oncancel} /></p>
    {/if}
  {:else if url && file.kind === 'image'}
    <button type="button" class="open" aria-label={text.file.open} onclick={onopen} {@attach focus}>
      <img src={url} alt="" onerror={onbroken} />
    </button>
  {:else if url}
    <!-- La personne vient de la demander. -->
    <!-- svelte-ignore a11y_media_has_caption, a11y_autoplay -->
    <video src={url} controls autoplay playsinline onerror={onbroken} {@attach focus}></video>
  {:else if failure}
    <p class="over">
      {downloadFailure(failure)}
      <button type="button" class="again" onclick={ask}>{text.file.retry}</button>
    </p>
  {:else if progress !== null}
    <!-- Une photo arrive vite : inutile de le dire. -->
    <p class={['over', { late: unasked }]}>
      <Transfer {progress} oncancel={cancel} {focus} />
    </p>
  {:else if !unasked || cancelled}
    <button type="button" class="ask" onclick={ask} {@attach focus}>
      <span class="over">
        <svg viewBox="0 0 16 16" aria-hidden="true">
          <path d={file.kind === 'video' ? 'M5 3v10l8-5z' : 'M8 2.5v8m-3.5-3L8 11l3.5-3.5M3 13.5h10'} />
        </svg>
        <span class="visually-hidden">
          {file.kind === 'video' ? text.file.play : text.file.show},
        </span>
        {sizeOf(file.size)}
      </span>
    </button>
  {/if}
</div>

<style>
  .picture {
    display: grid;
    position: relative;
    box-sizing: border-box;
    max-width: 100%;
    border-radius: 2px;
    background: var(--gum);
    overflow: hidden;
  }

  .picture > * {
    grid-area: 1 / 1;
    min-width: 0;
    min-height: 0;
  }

  img,
  video {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  video {
    background: #10174a;
    object-fit: contain;
  }

  .tiny img:not(.preview) {
    object-fit: scale-down;
  }

  .preview {
    position: absolute;
    inset: 0;
    filter: blur(10px);
    transform: scale(1.15);
  }

  .open,
  .ask {
    position: relative;
    width: 100%;
    height: 100%;
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }

  .open:focus-visible,
  .ask:focus-visible {
    outline: 3px solid #ffffff;
    outline-offset: -5px;
    box-shadow: inset 0 0 0 7px #2236a8;
  }

  .ask {
    display: grid;
  }

  /* Lisible sur n'importe quelle image. */
  .over {
    position: relative;
    box-sizing: border-box;
    place-self: center;
    max-width: calc(100% - 1rem);
    margin: 0;
    padding: 0.3rem 0.7rem;
    border-radius: var(--corner);
    background: #10174a;
    color: #ffffff;
    font-size: 0.95rem;
  }

  .ask .over {
    display: flex;
    gap: 0.4rem;
    align-items: center;
  }

  .over :global(:focus-visible) {
    outline-color: #ffffff;
    outline-offset: 0;
  }

  .again {
    padding: 0.25rem;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    text-decoration: underline;
    cursor: pointer;
  }

  svg {
    width: 1.2rem;
    fill: none;
    stroke: currentcolor;
    stroke-width: 1.6;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
</style>
