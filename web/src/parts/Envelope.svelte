<script lang="ts">
  import { WIDTH, HEIGHT, draw, tiles } from '../lib/lining.ts';
  import { EXAMPLE_ID } from '../lib/messages.ts';

  let {
    id = EXAMPLE_ID,
    size,
    mixing,
  }: {
    id?: string | undefined;
    /** `list` est petit seulement quand la liste est à côté d'une discussion. */
    size: 'open' | 'closed' | 'list' | 'small';
    mixing: boolean;
  } = $props();

  const STEP_MILLISECONDS = 40;
  const still = matchMedia('(prefers-reduced-motion: reduce)');

  let shown = $state.raw(tiles(EXAMPLE_ID));

  // Les carreaux tournent pendant l'attente, puis se rangent dans le dessin de l'ID.
  $effect(() => {
    const target = tiles(id);
    if (still.matches) {
      shown = target;
      return;
    }
    const timer = setInterval(() => {
      const movable = [...target.keys()].filter((i) => mixing || shown[i] !== target[i]);
      if (movable.length === 0) return clearInterval(timer);
      const chosen = movable[Math.floor(Math.random() * movable.length)];
      shown = shown.map((turned, i) => (i === chosen ? !turned : turned));
    }, STEP_MILLISECONDS);
    return () => clearInterval(timer);
  });
</script>

<div class={['flap', size]} aria-hidden="true">
  <svg width="100%" height="100%">
    <pattern id="lining" x="50%" width={WIDTH} height={HEIGHT} patternUnits="userSpaceOnUse">
      <path d={draw(shown)} />
    </pattern>
    <rect width="100%" height="100%" fill="url(#lining)" />
  </svg>
</div>

<style>
  .flap {
    flex: none;
    --height: 7rem;
    --glue: 0.6rem;
    --fold: calc(var(--height) * 0.42);
    height: var(--height);
    background: var(--gum);
    clip-path: polygon(0 0, 100% 0, 100% var(--fold), 50% 100%, 0 var(--fold));
    transition: height 0.35s ease;
  }

  .open {
    --height: clamp(10rem, 30vh, 17rem);
  }

  .small {
    --height: 3rem;
    --glue: 0.35rem;
  }

  @media (min-width: 50rem) {
    .list {
      --height: 3rem;
      --glue: 0.35rem;
    }
  }

  svg {
    display: block;
    background: var(--lining);
    clip-path: polygon(
      0 0,
      100% 0,
      100% calc(var(--fold) - var(--glue)),
      50% calc(100% - var(--glue)),
      0 calc(var(--fold) - var(--glue))
    );
  }

  path {
    fill: none;
    stroke: var(--lining-lines);
    stroke-width: 1.7;
  }

  @media (prefers-reduced-motion: reduce) {
    .flap {
      transition: none;
    }
  }
</style>
