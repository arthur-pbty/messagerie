<script lang="ts">
  import { APP_NAME } from '../lib/app.ts';

  /** Le titre de l'onglet reste dans l'historique : jamais le nom de quelqu'un. */
  let { text, tab = text }: { text: string; tab?: string } = $props();

  /** Un lecteur d'écran annonce ainsi chaque nouvel écran. */
  const focus = (heading: HTMLElement) => heading.focus({ preventScroll: true });
</script>

<svelte:head><title>{tab} - {APP_NAME}</title></svelte:head>

<h1 tabindex="-1" {@attach focus}>{text}</h1>
