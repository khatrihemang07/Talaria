<!-- The finished page in the live view's screen, scrolled to read on and pressed to be larger. -->
<script lang="ts">
  import { onMount, tick } from 'svelte';
  import type { Query } from '../query';
  import { resumePicture } from './resumePicture';

  let {
    id,
    query,
    enlarge,
    focus = false,
  }: {
    id: string;
    query: Query;
    enlarge: (src: string) => void;
    /** The user has just come back from the large page. */
    focus?: boolean;
  } = $props();

  let src = $state<string | null | undefined>(undefined);
  let press = $state<HTMLButtonElement>();
  onMount(() => {
    resumePicture(query, id)
      .then(async (got) => {
        src = got;
        await tick();
        if (focus) press?.focus({ preventScroll: true });
      })
      .catch(() => (src = null));
  });
</script>

<!-- The keyboard scrolls it too. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div class="screen made" role="group" aria-label="Resume" tabindex="0">
  {#if src}
    <button type="button" bind:this={press} aria-label="Enlarge the picture of the resume" onclick={() => enlarge(src!)}>
      <img {src} alt="The resume made for this job" />
    </button>
  {:else}
    <p class="sub" role="status">{src === null ? 'This picture could not be read.' : 'Reading'}</p>
  {/if}
</div>
