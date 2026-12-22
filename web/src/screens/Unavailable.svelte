<script lang="ts">
  import { text } from '../lib/messages.ts';
  import Title from '../parts/Title.svelte';
</script>

<Title text={text.unavailable.title} />
<p>{text.unavailable.advice}</p>
<button type="button" class="button primary" onclick={() => location.reload()}>
  {text.unavailable.reload}
</button>
