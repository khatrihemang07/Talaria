<!-- A small picture of a page, read once it comes into view; a tile of words where there is none. -->
<script lang="ts">
  import { onMount } from 'svelte';
  import type { BodyHost } from '../../lib/modules/types';
  import { picture } from './adapter';
  import type { ApplyPage } from './types';

  let { id, page, host }: { id: string; page: ApplyPage; host: BodyHost } = $props();
  let data = $state<string | null>(null);
  let box = $state<HTMLElement>();

  onMount(() => {
    if (!page.before && !page.after) return;
    const module = host.module();
    const read = () =>
      picture(module.query, id, page.number, page.after)
        .then((got) => (data = got.data))
        .catch(() => (data = null));
    // Without a way to tell what is in view, it is read at once.
    if (typeof IntersectionObserver === 'undefined') return void read();
    const watch = new IntersectionObserver((seen) => {
      if (!seen.some((s) => s.isIntersecting)) return;
      watch.disconnect();
      void read();
    });
    watch.observe(box!);
    return () => watch.disconnect();
  });
</script>

<span class="thumb" aria-hidden="true" bind:this={box}>
  {#if data}
    <img src="data:image/webp;base64,{data}" alt="" />
  {:else}
    <span>{page.title || page.site}</span>
  {/if}
</span>
