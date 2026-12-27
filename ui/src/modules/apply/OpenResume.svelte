<!-- Opens the resume a job goes with, on the Mac only. -->
<script lang="ts">
  import type { BodyHost } from '../../lib/modules/types';
  import { useApp } from '../../shell/store.svelte';
  import { acts } from './adapter';
  import type { ApplyJob } from './types';

  let { job, canOpen, host }: { job: ApplyJob; canOpen: boolean; host: BodyHost } = $props();

  const app = useApp();
</script>

{#if job.resumeFile && canOpen}
  <!-- The Sandbox's engine asks nothing of the system, so a press there would do nothing. -->
  {#if app.engine?.sandbox}
    <p class="sub">The Sandbox opens no files.</p>
  {:else}
    <button type="button" class="btn" disabled={host.off} onclick={() => host.run({ label: 'Open the resume', stays: true, act: () => acts.openResume(job.row.id) })}>Open the resume</button>
  {/if}
{/if}
