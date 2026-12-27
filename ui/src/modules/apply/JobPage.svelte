<!-- A job's full page: the job itself, every attempt, and the messages. -->
<script lang="ts">
  import { arrowStep } from '../../lib/design/radio';
  import type { BodyHost, ItemRead } from '../../lib/modules/types';
  import Attempts from './Attempts.svelte';
  import JobTab from './JobTab.svelte';
  import Messages from './Messages.svelte';
  import { tabKey } from './stops';
  import type { ApplyJob } from './types';
  import { markOf, takesMessage, when } from './words';

  let { id, read, host }: { id: string; read: ItemRead; host: BodyHost } = $props();
  const job = $derived(read.state === 'missing' ? undefined : (read.value as ApplyJob | undefined));

  const TABS = [
    { id: 'job', name: 'Job' },
    { id: 'attempts', name: 'Attempts' },
    { id: 'messages', name: 'Messages' },
  ];
  const tab = $derived(TABS.find((t) => t.id === host.draft(tabKey(id)))?.id ?? 'job');
  const pick = (next: string) => host.setDraft(tabKey(id), next);
  function step(n: number) {
    pick(TABS[n]!.id);
    document.getElementById(`apply-tab-${TABS[n]!.id}`)?.focus();
  }
</script>

{#if !job}
  <p class="quiet" role="status">{read.state === 'offline' ? 'That is not in the saved copy.' : read.state === 'failed' ? read.reason : 'Reading'}</p>
{:else}
  {@const mark = markOf(job.row)}
  <div class="jobpage">
    <div class="ptitle">
      <h2>{job.row.title || job.row.site}</h2>
      <p><span class="state {mark.tone}">{mark.label}</span><span class="sub">{[job.row.place, when(job.row.at, host.screen.now.date)].filter(Boolean).join(' · ')}</span></p>
    </div>
    <div class="ptabs" role="tablist" aria-label="Sections">
      {#each TABS as t, i (t.id)}
        <button type="button" role="tab" id="apply-tab-{t.id}" aria-controls="apply-panel" aria-selected={tab === t.id} tabindex={tab === t.id ? 0 : -1} onclick={() => pick(t.id)} onkeydown={(e) => arrowStep(e, i, TABS.length, step)}>{t.name}</button>
      {/each}
    </div>
    <div role="tabpanel" id="apply-panel" aria-labelledby="apply-tab-{tab}">
      {#if tab === 'attempts'}
        <div class="doc"><Attempts {job} {host} /></div>
      {:else if tab === 'messages'}
        <div class="doc">
          {#if !job.messages.length && takesMessage(job.row)}<p class="sub">Say what you know or what you want done. Your message is enough.</p>{/if}
          <Messages {job} {host} />
        </div>
      {:else}
        <JobTab {job} {host} />
      {/if}
    </div>
  </div>
{/if}
