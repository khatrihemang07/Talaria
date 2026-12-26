<!-- The pages as they looked, read one at a time once they are shown. -->
<script lang="ts">
  import { untrack } from 'svelte';
  import type { BodyHost } from '../../lib/modules/types';
  import { picture } from './adapter';
  import type { ApplyPage } from './types';

  let { id, pages, host, open }: { id: string; pages: ApplyPage[]; host: BodyHost; open: boolean } =
    $props();

  const shown = $derived(pages.filter((p) => p.picture));
  let unfolded = $state(untrack(() => open));
  let pictures = $state<Record<number, string | null>>({});
  let enlarged = $state<number | null>(null);
  let reading = false;

  /** The next picture not yet asked for; each waits for the one before. */
  async function read() {
    if (reading) return;
    reading = true;
    const module = untrack(() => host.module());
    for (;;) {
      const next = shown.find((p) => pictures[p.number] === undefined);
      if (!next || !unfolded) break;
      try {
        pictures[next.number] = (await picture(module.query, id, next.number)).data;
      } catch {
        pictures[next.number] = null;
      }
    }
    reading = false;
  }
  $effect(() => {
    void shown;
    if (unfolded) untrack(() => void read());
  });
</script>

<details class="fold" bind:open={unfolded}>
  <summary>Pictures of the pages</summary>
  <div class="shots">
    {#each unfolded ? shown : [] as page (page.number)}
      {@const data = pictures[page.number]}
      <figure class:big={enlarged === page.number}>
        {#if data}
          <button type="button" class="shot" aria-label="Enlarge page {page.number}" aria-pressed={enlarged === page.number} onclick={() => (enlarged = enlarged === page.number ? null : page.number)}>
            <img src="data:image/webp;base64,{data}" alt="Page {page.number}, {page.title}" />
          </button>
        {:else}
          <div class="shot waiting" role="status">{data === null ? 'This picture could not be read.' : 'Reading'}</div>
        {/if}
        <figcaption class="sub">{page.title || page.site}</figcaption>
      </figure>
    {/each}
  </div>
</details>
