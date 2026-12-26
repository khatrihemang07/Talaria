<!-- A mail written in plain text, in Talaria's own type, with its links working. -->
<script lang="ts">
  import { openLink } from '../../lib/client/open-link';
  import type { BodyHost } from '../../lib/modules/types';
  import { followLink, linkParts } from './links';

  let { text, host }: { text: string; host: BodyHost } = $props();

  const parts = $derived(linkParts(text));

  function follow(event: MouseEvent, href: string) {
    event.preventDefault();
    followLink(href, '', host.confirm, openLink);
  }
</script>

<div class="plain">{#each parts as part, i (i)}{#if part.href}<a href={part.href} title={part.href} onclick={(e) => follow(e, part.href!)} onauxclick={(e) => follow(e, part.href!)}>{part.text}</a>{:else}{part.text}{/if}{/each}</div>
