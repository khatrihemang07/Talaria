<!-- One mail as it will look in its folder: who, headline and detail, and when. -->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { MailItem } from './types';
  import { mailWhen } from './words';

  let { item, action }: { item: MailItem; action: Snippet } = $props();
  const initials = $derived.by(() => {
    const words = item.who.trim().split(/\s+/);
    const last = words.length > 1 ? (words.at(-1)?.[0] ?? '') : '';
    return ((words[0]?.[0] ?? '') + last).toUpperCase();
  });
</script>

<li class="mf-row" class:unread={item.unread}>
  <span class="mf-face" aria-hidden="true">{initials}</span>
  <span class="mf-words">
    {#if item.unread}<span class="sr">Unread. </span>{/if}
    <span class="mf-who">{item.who}</span>
    <span class="mf-what"><span class="mf-headline">{item.headline}</span><span class="mf-detail">{item.detail}</span></span>
    <time datetime={item.at}>{mailWhen(item.at)}</time>
  </span>
  {@render action()}
</li>
