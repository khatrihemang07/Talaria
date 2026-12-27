<!-- A job's mails, newest first and apart from the messages. The window keeps to the newest two. -->
<script lang="ts">
  import type { BodyHost } from '../../lib/modules/types';
  import MailRow from './MailRow.svelte';
  import { tabKey } from './stops';
  import type { ApplyJob } from './types';

  let { job, host, latest = 0 }: { job: ApplyJob; host: BodyHost; latest?: number } = $props();
  const shown = $derived(latest ? job.mails.slice(0, latest) : job.mails);
  const id = $derived(job.row.id);
  const all = () =>
    host.run({ label: 'All mails', page: { module: 'apply', id }, run: () => host.setDraft(tabKey(id), 'job') });
</script>

<div class="mails">
  {#each shown as mail (mail.id)}<MailRow {mail} {host} />{/each}
</div>
{#if latest && job.mails.length > latest}
  <button type="button" class="link earlier" onclick={all}>All {job.mails.length} mails</button>
{/if}
