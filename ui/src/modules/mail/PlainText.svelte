<!-- A mail written in plain text, in Talaria's own type, with its links working. -->
<script lang="ts">
  import { openLink } from '../../lib/client/open-link';

  let { text }: { text: string } = $props();

  const LINK = /(https?:\/\/[^\s<>"]+[^\s<>".,;:!?)\]}'])|([\w.+-]+@[\w-]+(?:\.[\w-]+)+)/g;

  const parts = $derived.by(() => {
    const out: { text: string; href?: string }[] = [];
    let at = 0;
    for (const found of text.matchAll(LINK)) {
      out.push({ text: text.slice(at, found.index) });
      out.push({ text: found[0], href: found[1] ?? `mailto:${found[2]}` });
      at = found.index + found[0].length;
    }
    out.push({ text: text.slice(at) });
    return out;
  });

  function follow(event: MouseEvent, href: string) {
    event.preventDefault();
    openLink(href);
  }
</script>

<div class="plain">{#each parts as part, i (i)}{#if part.href}<a href={part.href} onclick={(e) => follow(e, part.href!)} onauxclick={(e) => follow(e, part.href!)}>{part.text}</a>{:else}{part.text}{/if}{/each}</div>
