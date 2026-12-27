<!-- A job's window: where it stands and what it needs, the key facts, and the message box. -->
<script lang="ts">
  import type { BodyHost, ItemRead } from '../../lib/modules/types';
  import JobButtons from './JobButtons.svelte';
  import KeyFacts from './KeyFacts.svelte';
  import Mails from './Mails.svelte';
  import Messages from './Messages.svelte';
  import Probable from './Probable.svelte';
  import Standing from './Standing.svelte';
  import type { ApplyJob } from './types';

  let {
    read,
    canOpen,
    host,
  }: { read: ItemRead<ApplyJob>; canOpen: boolean; host: BodyHost } = $props();

  const job = $derived(read.state === 'missing' ? undefined : read.value);
  const row = $derived(job?.row);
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
  {#if job.probable}<Probable probable={job.probable} {host} />{/if}
  <KeyFacts {job} {canOpen} {host} />
  {#if job.mails.length}
    <section class="block" aria-label="Mails">
      <h3>Mails</h3>
      <Mails {job} {host} latest={2} />
    </section>
  {/if}
  <section class="block" aria-label="Messages">
    <h3>Messages</h3>
    {#key row.id}<Messages {job} {host} latest={4} />{/key}
  </section>

  <div class="actions more-actions">
    <JobButtons {job} {host} />
  </div>
{/if}
