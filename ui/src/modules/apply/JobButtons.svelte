<!-- The quiet things that can be done with any job, the same in its window and on its page. -->
<script lang="ts">
  import { openLink } from '../../lib/client/open-link';
  import type { BodyHost } from '../../lib/modules/types';
  import { acts } from './adapter';
  import { copyText } from './copy';
  import type { ApplyJob } from './types';
  import { isOver } from './words';

  let { job, host }: { job: ApplyJob; host: BodyHost } = $props();
  const row = $derived(job.row);
  /** Where Not applying is not already among the job's own actions, or out of the question. */
  const droppable = $derived(
    !isOver(row) && row.state !== 'running' && !['review', 'trouble'].includes(row.stop ?? ''),
  );
  const copy = async () =>
    host.notify((await copyText(job.link)) ? 'Link copied.' : 'The link could not be copied.');
</script>

{#if isOver(row)}<button type="button" class="btn plain" onclick={() => openLink(job.link)}>Open the posting</button>{/if}
<button type="button" class="btn plain" onclick={copy}>Copy link</button>
{#if droppable}
  <button type="button" class="btn plain" disabled={host.off} onclick={() => host.run({ label: 'Not applying', act: () => acts.notApplying(row.id) })}>Not applying</button>
{/if}
<button type="button" class="btn plain" disabled={host.off} onclick={() => host.run({ label: 'Remove', act: () => acts.remove(row.id) })}>Remove</button>
