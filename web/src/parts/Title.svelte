<script lang="ts">
  import { APP_NAME } from '../lib/app.ts';

  let { text }: { text: string } = $props();

  /** Un lecteur d'écran annonce ainsi chaque nouvel écran. */
  const focus = (heading: HTMLElement) => heading.focus({ preventScroll: true });
</script>

<svelte:head><title>{text} - {APP_NAME}</title></svelte:head>

<h1 tabindex="-1" {@attach focus}>{text}</h1>
