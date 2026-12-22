<script lang="ts">
  import { text } from '../lib/messages.ts';
  import type { Session } from '../lib/session.svelte.ts';
  import Title from '../parts/Title.svelte';

  let { session }: { session: Session } = $props();
</script>

<Title text={text.elsewhere.title} />
<button type="button" class="button primary" onclick={() => session.useHere()}>
  {text.elsewhere.useHere}
</button>
