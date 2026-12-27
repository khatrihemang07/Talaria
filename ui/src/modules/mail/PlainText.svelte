<!-- A mail written in plain text, in Talaria's own type, with its links working. -->
<script lang="ts">
  import { openLink } from '../../lib/client/open-link';
  import type { BodyHost } from '../../lib/modules/types';
  import { linkParts, pressLink } from './links';
  import { quotedParts } from './quoted';
  import { breakable } from './safe-html';

  let { text, host }: { text: string; host: BodyHost } = $props();

  const parts = $derived(quotedParts(text));
  let shown = $state<Record<number, boolean>>({});

  const follow = (event: Event, href: string) =>
    pressLink(event, href, () => '', host.confirm, openLink);
</script>

{#snippet words(said: string)}{#each linkParts(said) as part, i (i)}{#if part.href}<a href={part.href} title={part.href} onclick={(e) => follow(e, part.href!)} onauxclick={(e) => follow(e, part.href!)} oncontextmenu={(e) => follow(e, part.href!)} draggable="false">{part.text}</a>{:else}{breakable(part.text)}{/if}{/each}{/snippet}

<div class="plain">{#each parts as part, i (i)}{#if part.quoted}<button type="button" class="link quotefold" aria-expanded={!!shown[i]} onclick={() => (shown[i] = !shown[i])}>{shown[i] ? 'Hide quoted text' : 'Show quoted text'}</button>{#if shown[i]}<span class="quoted">{@render words(part.text)}</span>{/if}{:else}{@render words(part.text.replace(/^\n+|\n+$/g, ''))}{/if}{/each}</div>
