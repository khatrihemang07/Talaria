<!-- A job's window: where it stands and what it needs, the key facts, and the message box. -->
<script lang="ts">
  import type { BodyHost, ItemRead } from '../../lib/modules/types';
  import { openLink } from '../../lib/client/open-link';
  import { acts } from './adapter';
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
  /** Applied, or stopped for good: there is nothing left to drop. */
  const over = $derived(!!row && row.stage !== 'ready' && (row.state === 'applied' || (row.state === 'stopped' && !row.waits)));
  const talks = $derived(!!job && (job.messages.length > 0 || row?.state === 'stopped' || !!row?.again));

  async function copy() {
    if (!job) return;
    try {
      await navigator.clipboard.writeText(job.link);
      host.notify('Link copied.');
    } catch {
      host.notify('The link could not be copied.');
    }
  }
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
    {#if over}<button type="button" class="btn plain" onclick={() => openLink(job.link)}>Open the posting</button>{/if}
    <button type="button" class="btn plain" onclick={copy}>Copy link</button>
    {#if !over && row.state !== 'running' && !['review', 'trouble'].includes(row.stop ?? '')}
      <button type="button" class="btn plain" disabled={host.off} onclick={() => host.run({ label: 'Not applying', act: () => acts.notApplying(row.id) })}>Not applying</button>
    {/if}
    <button type="button" class="btn plain" disabled={host.off} onclick={() => host.run({ label: 'Remove', act: () => acts.remove(row.id) })}>Remove</button>
  </div>
{/if}
