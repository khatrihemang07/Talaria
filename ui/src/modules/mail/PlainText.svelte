<!-- A mail written in plain text, in Talaria's own type, with its links working. -->
<script lang="ts">
  import { openLink } from '../../lib/client/open-link';
  import type { BodyHost } from '../../lib/modules/types';
  import { linkParts, pressLink } from './links';
  import { breakable } from './safe-html';

  let { text, host }: { text: string; host: BodyHost } = $props();

  const parts = $derived(linkParts(text));

  const follow = (event: Event, href: string) =>
    pressLink(event, href, () => '', host.confirm, openLink);
</script>

<div class="plain">{#each parts as part, i (i)}{#if part.href}<a href={part.href} title={part.href} onclick={(e) => follow(e, part.href!)} onauxclick={(e) => follow(e, part.href!)} oncontextmenu={(e) => follow(e, part.href!)} draggable="false">{part.text}</a>{:else}{breakable(part.text)}{/if}{/each}</div>
