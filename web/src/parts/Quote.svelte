<script lang="ts">
  import type { Message } from '../core/types.ts';
  import { text } from '../lib/messages.ts';

  let {
    message,
    author,
  }: {
    /** `null` : introuvable. `undefined` : pas encore trouvé. */
    message: Message | null | undefined;
    author: string;
  } = $props();

  const excerpt = $derived.by(() => {
    if (!message) return message === null ? text.message.lost : '';
    return message.kind === 'text' ? message.text : text.message.notice[message.kind];
  });
</script>

<!-- La place est prise avant de savoir : rien ne bouge ensuite. -->
<span class="quote">
  {#if message}<strong>{author}</strong>{/if}
  <span class="excerpt">{excerpt}&nbsp;</span>
</span>

<style>
  .quote {
    display: block;
    padding-left: 0.6rem;
    border-left: 3px solid currentcolor;
    font-size: 0.95rem;
    line-height: 1.35;
  }

  .quote > * {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
