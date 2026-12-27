<!-- The few things worth knowing before anything else, and which resume goes. -->
<script lang="ts">
  import type { BodyHost } from '../../lib/modules/types';
  import { acts } from './adapter';
  import OpenResume from './OpenResume.svelte';
  import type { ApplyJob } from './types';
  import { notedName, notedValue, when } from './words';

  let { job, canOpen, host }: { job: ApplyJob; canOpen: boolean; host: BodyHost } = $props();

  /** The window keeps to these; the page lists all of them beside it. */
  const KEY = ['pay', 'experience', 'place', 'office', 'closes'];
  const facts = $derived(job.facts.filter((f) => KEY.includes(f.name)));
</script>

<dl class="dl keyfacts">
  {#each facts as f (f.name)}<dt>{notedName(f.name)}</dt><dd>{notedValue(f.value)}</dd>{/each}
  <dt>Site</dt><dd>{job.row.site}</dd>
  <dt>Added</dt><dd>{when(job.addedAt, host.screen.now.date)}</dd>
  <!-- Said above until a mail had something to say. -->
  {#if job.row.heard && job.reference}<dt>Reference</dt><dd class="sel">{job.reference}</dd>{/if}
  {#if job.resume || job.resumeWhy}
    <dt>{job.row.state === 'applied' ? 'Resume sent' : 'Resume'}</dt>
    <dd>
      {#if job.resume}<span>{job.resume}</span>{/if}
      {#if job.resumeWhy}<span class="sub">{job.resumeWhy}</span>{/if}
      <OpenResume {job} {canOpen} {host} />
    </dd>
  {/if}
</dl>
