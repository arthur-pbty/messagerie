<script lang="ts">
  let { name, crossed = false }: { name: keyof typeof PATHS; crossed?: boolean } = $props();
</script>

<script module lang="ts">
  const PHONE =
    'M3.4 2h2.2l1.3 3-1.6 1.2a8.2 8.2 0 0 0 4.5 4.5L11 9.1l3 1.3v2.2A1.4 1.4 0 0 1 12.6 14 10.6 10.6 0 0 1 2 3.4 1.4 1.4 0 0 1 3.4 2z';
  const PATHS = {
    audio: PHONE,
    hangUp: PHONE,
    video: 'M1.5 4.3h8.4v7.4H1.5zM9.9 7.2l4.6-2.5v6.6L9.9 8.8',
    micro:
      'M8 1.5a2 2 0 0 1 2 2V8a2 2 0 0 1-4 0V3.5a2 2 0 0 1 2-2zM3.5 7.5a4.5 4.5 0 0 0 9 0M8 12v2.5',
    turn: 'M3 6.6a5.2 5.2 0 0 1 9.7-1M13 9.4a5.2 5.2 0 0 1-9.7 1M12.9 2.4v3.2H9.7M3.1 13.6v-3.2h3.2',
  };
</script>

<svg viewBox="0 0 16 16" class={name} aria-hidden="true">
  <path d={PATHS[name]} />
  {#if crossed}<path d="m2 2 12 12" />{/if}
</svg>

<style>
  svg {
    flex: none;
    width: 1.35rem;
    fill: none;
    stroke: currentcolor;
    stroke-width: 1.4;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  /* Le combiné est reposé. */
  .hangUp {
    transform: rotate(135deg);
  }
</style>
