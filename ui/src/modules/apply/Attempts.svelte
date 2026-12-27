<!-- Every go at a job, newest first: how it ended, and each page before and after it. -->
<script lang="ts">
  import { untrack } from 'svelte';
  import type { BodyHost } from '../../lib/modules/types';
  import Attempt from './Attempt.svelte';
  import { livePanel } from './live';
  import type { ApplyJob } from './types';

  let { job, host }: { job: ApplyJob; host: BodyHost } = $props();
  const running = $derived(job.row.state === 'running');
  const newest = $derived(untrack(() => job.attempts[0]?.number));
</script>

{#if running}
  <button type="button" class="btn" onclick={() => host.screen.panel(livePanel())}>Watch it</button>
{/if}
{#each job.attempts as a (a.number)}
  <Attempt id={job.row.id} attempt={a} {host} open={a.number === newest} />
{:else}
  <div class="empty">
    <h2>No attempts yet</h2>
    <p>Each go at this job is kept here, with its pictures and steps.</p>
  </div>
{/each}
