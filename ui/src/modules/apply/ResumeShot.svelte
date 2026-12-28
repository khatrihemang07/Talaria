<!-- The resume made for a job, small on its page and enlarged by pressing it. -->
<script lang="ts">
  import { onMount } from 'svelte';
  import type { BodyHost } from '../../lib/modules/types';
  import { resumePicture } from './resumePicture';
  import Zoom from './Zoom.svelte';

  let { id, host }: { id: string; host: BodyHost } = $props();

  let src = $state<string | null | undefined>(undefined);
  let big = $state(false);
  /** A phone's picture is as wide as the screen already, so it opens larger, in a sheet. */
  function enlarge() {
    if (!host.screen.phone) return void (big = !big);
    const props = { src, title: 'The resume made for this job' };
    host.screen.panel({ label: props.title, kind: 'modal', component: Zoom, props });
  }
  onMount(() => {
    resumePicture(host.module().query, id)
      .then((got) => (src = got))
      .catch(() => (src = null));
  });
</script>

<div class="shots madeshot">
  <figure class:big>
    {#if src}
      <button type="button" class="shot" aria-label="Enlarge the picture of the resume" aria-pressed={host.screen.phone ? undefined : big} aria-haspopup={host.screen.phone ? 'dialog' : undefined} onclick={enlarge}>
        <img {src} alt="The resume made for this job" />
      </button>
    {:else}
      <div class="shot waiting" role="status">{src === null ? 'This picture could not be read.' : 'Reading'}</div>
    {/if}
  </figure>
</div>
