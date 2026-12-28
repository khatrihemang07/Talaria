<!-- The resume made for a job: the whole page, small, and pressed to be read. -->
<script lang="ts">
  import { onMount } from 'svelte';
  import type { BodyHost } from '../../lib/modules/types';
  import { RESUME_TITLE, readingStart, resumePicture } from './resumePicture';
  import Zoom from './Zoom.svelte';

  let { id, host }: { id: string; host: BodyHost } = $props();

  let src = $state<string | null | undefined>(undefined);
  function enlarge() {
    const props = { src, title: RESUME_TITLE, made: true, start: readingStart(host.screen.phone) };
    host.screen.panel({ label: RESUME_TITLE, kind: 'wide', component: Zoom, props });
  }
  onMount(() => {
    resumePicture(host.module().query, id)
      .then((got) => (src = got))
      .catch(() => (src = null));
  });
</script>

<div class="shots madeshot">
  <figure>
    {#if src}
      <button type="button" class="shot" aria-label="Enlarge the picture of the resume" aria-haspopup="dialog" onclick={enlarge}>
        <img {src} alt="The resume made for this job" />
      </button>
    {:else}
      <div class="shot waiting" role="status">{src === null ? 'This picture could not be read.' : 'Reading'}</div>
    {/if}
  </figure>
</div>
