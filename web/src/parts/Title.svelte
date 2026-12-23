<script lang="ts">
  import { APP_NAME } from '../lib/app.ts';
  import { getUnread } from '../lib/unread.ts';

  /** Le titre de l'onglet reste dans l'historique : jamais le nom de quelqu'un. */
  let { text, tab = text }: { text: string; tab?: string } = $props();

  const unread = getUnread();
  const title = $derived(
    `${unread() ? `(${unread()}) ` : ''}${tab ? `${tab} - ` : ''}${APP_NAME}`,
  );

  /** Un lecteur d'écran annonce ainsi chaque nouvel écran. */
  const focus = (heading: HTMLElement) => heading.focus({ preventScroll: true });
</script>

<svelte:head><title>{title}</title></svelte:head>

<h1 tabindex="-1" {@attach focus}>{text}</h1>
