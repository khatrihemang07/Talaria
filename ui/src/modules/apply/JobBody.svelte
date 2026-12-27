<!-- A job's window: where it stands and what it needs, the key facts, and the message box. -->
<script lang="ts">
  import type { BodyHost, ItemRead } from '../../lib/modules/types';
  import JobButtons from './JobButtons.svelte';
  import KeyFacts from './KeyFacts.svelte';
  import Messages from './Messages.svelte';
  import Standing from './Standing.svelte';
  import type { ApplyJob } from './types';

  let {
    read,
    canOpen,
    host,
  }: { read: ItemRead<ApplyJob>; canOpen: boolean; host: BodyHost } = $props();

  const job = $derived(read.state === 'missing' ? undefined : read.value);
  const row = $derived(job?.row);
  const talks = $derived(!!job && (job.messages.length > 0 || row?.state === 'stopped' || !!row?.again));
</script>

{#if !job || !row}
  {#if read.state === 'missing'}
    <p>That job is no longer here.</p>
  {:else if read.state === 'offline'}
    <p class="sub" role="status">That is not in the saved copy.</p>
  {:else if read.state === 'failed'}
    <p class="err" role="alert">{read.reason}</p>
  {:else}
    <p class="sub" role="status">Reading</p>
  {/if}
{:else}
  <Standing {job} {canOpen} {host} />
  <KeyFacts {job} {canOpen} {host} />
  {#if talks}
    <section class="block" aria-label="Messages">
      <h3>Messages</h3>
      <Messages {job} {host} latest={4} />
    </section>
  {/if}

  <div class="actions more-actions">
    <JobButtons {job} {host} />
  </div>
{/if}
