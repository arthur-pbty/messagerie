<script lang="ts">
  import { text } from '../lib/messages.ts';

  let { label = text.copy, content }: { label?: string; content: string } = $props();

  let copied = $state(false);

  async function copy() {
    await navigator.clipboard.writeText(content);
    copied = true;
    setTimeout(() => (copied = false), 2_000);
  }
</script>

<button type="button" class="button small" onclick={copy}>
  <span aria-live="polite">{copied ? text.copied : label}</span>
</button>
