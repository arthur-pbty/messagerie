<script lang="ts">
  import { draw, tiles } from '../lib/lining.ts';

  /** Le rabat de l'enveloppe d'un ami, en petit : on n'en voit qu'un coin. */
  let { id }: { id: string } = $props();
</script>

<svg viewBox="0 0 120 80" aria-hidden="true"><path d={draw(tiles(id))} /></svg>

<style>
  svg {
    flex: none;
    width: 4rem;
    background: var(--lining);
    clip-path: polygon(0 0, 100% 0, 100% 55%, 50% 100%, 0 55%);
  }

  path {
    fill: none;
    stroke: var(--lining-lines);
    stroke-width: 2.6;
  }
</style>
