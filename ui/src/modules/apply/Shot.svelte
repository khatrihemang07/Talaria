<!-- One picture of a page, read when it is shown and enlarged by pressing it. -->
<script lang="ts">
  import { onMount } from 'svelte';
  import type { BodyHost } from '../../lib/modules/types';
  import { picture } from './adapter';
  import Zoom from './Zoom.svelte';

  let { id, page, nth, after, label, host }: { id: string; page: number; nth: number; after: boolean; label: string; host: BodyHost } =
    $props();

  let data = $state<string | null | undefined>(undefined);
  let big = $state(false);
  /** A phone's picture is as wide as the screen already, so it opens larger, in a sheet. */
  function enlarge() {
    if (!host.screen.phone) return void (big = !big);
    const props = { src: `data:image/webp;base64,${data}`, title: `Page ${nth}, ${label.toLowerCase()}` };
    host.screen.panel({ label: props.title, kind: 'modal', component: Zoom, props });
  }
  onMount(() => {
    const module = host.module();
    picture(module.query, id, page, after)
      .then((got) => (data = got.data))
      .catch(() => (data = null));
  });
</script>

<figure class:big>
  {#if data}
    <button type="button" class="shot" aria-label="Enlarge the picture of page {nth}, {label.toLowerCase()}" aria-pressed={host.screen.phone ? undefined : big} aria-haspopup={host.screen.phone ? 'dialog' : undefined} onclick={enlarge}>
      <img src="data:image/webp;base64,{data}" alt="Page {nth}, {label.toLowerCase()}" />
    </button>
  {:else}
    <div class="shot waiting" role="status">{data === null ? 'This picture could not be read.' : 'Reading'}</div>
  {/if}
  <figcaption class="sub">{label}</figcaption>
</figure>
