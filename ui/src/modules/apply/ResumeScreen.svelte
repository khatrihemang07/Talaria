<!-- The finished page in the live view's screen, as wide as it and scrolled to read on. -->
<script lang="ts">
  import { onMount } from 'svelte';
  import type { Query } from '../query';
  import { resumePicture } from './resumePicture';

  let { id, query }: { id: string; query: Query } = $props();

  let src = $state<string | null | undefined>(undefined);
  onMount(() => {
    resumePicture(query, id)
      .then((got) => (src = got))
      .catch(() => (src = null));
  });
</script>

<!-- The keyboard scrolls it too. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div class="screen made" role="group" aria-label="Resume" tabindex="0">
  {#if src}
    <img {src} alt="The resume made for this job" />
  {:else}
    <p class="sub" role="status">{src === null ? 'This picture could not be read.' : 'Reading'}</p>
  {/if}
</div>
