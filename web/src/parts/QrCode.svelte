<script lang="ts">
  let { squares, label }: { squares: boolean[][]; label: string } = $props();

  /** Le blanc demandé autour, sans quoi un téléphone ne le reconnaît pas. */
  const MARGIN = 4;

  const side = $derived(squares.length + 2 * MARGIN);
  const path = $derived(
    squares
      .flatMap((row, y) => row.map((black, x) => (black ? `M${x} ${y}h1v1h-1z` : '')))
      .join(''),
  );
</script>

<svg viewBox="{-MARGIN} {-MARGIN} {side} {side}" role="img" aria-label={label}>
  <path d={path} />
</svg>

<style>
  /* Toujours foncé sur blanc : beaucoup de téléphones ne lisent pas l'inverse. */
  svg {
    display: block;
    width: 100%;
    max-width: 18rem;
    margin: 0 auto;
    background: #ffffff;
    shape-rendering: crispedges;
  }

  path {
    fill: #161e5c;
  }
</style>
