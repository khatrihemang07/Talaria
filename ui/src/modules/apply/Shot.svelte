<!-- One picture of a page, read when it is shown and enlarged by pressing it. -->
<script lang="ts">
  import { onMount } from 'svelte';
  import type { BodyHost } from '../../lib/modules/types';
  import { picture } from './adapter';

  let { id, page, after, label, host }: { id: string; page: number; after: boolean; label: string; host: BodyHost } =
    $props();

  let data = $state<string | null | undefined>(undefined);
  let big = $state(false);
  onMount(() => {
    const module = host.module();
    picture(module.query, id, page, after)
      .then((got) => (data = got.data))
      .catch(() => (data = null));
  });
</script>

<figure class:big>
  {#if data}
    <button type="button" class="shot" aria-label="Enlarge the picture of page {page}, {label.toLowerCase()}" aria-pressed={big} onclick={() => (big = !big)}>
      <img src="data:image/webp;base64,{data}" alt="Page {page}, {label.toLowerCase()}" />
    </button>
  {:else}
    <div class="shot waiting" role="status">{data === null ? 'This picture could not be read.' : 'Reading'}</div>
  {/if}
  <figcaption class="sub">{label}</figcaption>
</figure>
