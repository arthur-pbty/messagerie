<script lang="ts">
  import { BARS } from '../lib/recorder.svelte.ts';

  /** Le dessin d'un son. `done`, de 0 à 1 : ce qui a déjà été écouté. */
  let { bars, done = 1 }: { bars: number[]; done?: number } = $props();

  const HEIGHT = 32;
  const shown = $derived([...bars.slice(0, BARS), ...Array(Math.max(0, BARS - bars.length)).fill(0)]);
  /** Un silence reste un point. */
  const tall = (bar: number) => Math.max(2, (bar / 255) * HEIGHT);
</script>

<svg class="bars" viewBox="0 0 {BARS * 4} {HEIGHT}" preserveAspectRatio="none" aria-hidden="true">
  {#each shown as bar, index (index)}
    <rect
      class={{ ahead: index >= done * BARS }}
      x={index * 4 + 0.75}
      y={(HEIGHT - tall(bar)) / 2}
      width="2.5"
      height={tall(bar)}
    />
  {/each}
</svg>

<style>
  svg {
    display: block;
    width: 100%;
    height: 2rem;
    fill: currentcolor;
  }

  .ahead {
    opacity: 0.45;
  }
</style>
