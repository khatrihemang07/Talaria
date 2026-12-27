<!-- The company, which the user can correct, and the other jobs there. -->
<script lang="ts">
  import { tick } from 'svelte';
  import type { BodyHost } from '../../lib/modules/types';
  import { acts } from './adapter';
  import type { ApplyJob } from './types';
  import { DEFAULT_VIEW } from './view';

  let { job, host }: { job: ApplyJob; host: BodyHost } = $props();
  let renaming = $state(false);
  let name = $state('');
  let field = $state<HTMLInputElement>();

  async function correct() {
    name = job.row.company;
    renaming = true;
    await tick();
    field?.select();
  }
  async function save() {
    if (!name.trim()) return field?.focus();
    const { name: act, input } = acts.companySave(job.row.id, name.trim());
    if (await host.screen.act(act, input)) renaming = false;
  }
  function others() {
    host.screen.setView({
      ...DEFAULT_VIEW,
      filters: [{ column: 'job', values: [job.row.company], from: null, to: null, text: null }],
    });
    host.screen.back();
  }
  function keyed(e: KeyboardEvent) {
    if (e.key === 'Enter') void save();
    else if (e.key === 'Escape') renaming = false;
    else return;
    e.preventDefault();
    e.stopPropagation();
  }
</script>

{#if renaming}
  <div class="rename">
    <input class="field" aria-label="Company name" bind:value={name} bind:this={field} onkeydown={keyed} />
    <button type="button" class="btn primary" disabled={host.off} onclick={save}>Save</button>
    <button type="button" class="btn" onclick={() => (renaming = false)}>Cancel</button>
  </div>
{:else}
  <span class="cofact">
    <span>{job.row.company || 'Not read yet'}</span>
    <button type="button" class="link" disabled={host.off} onclick={correct}>Correct the name</button>
    {#if job.others && job.row.company}
      <button type="button" class="link" onclick={others}>{job.others === 1 ? '1 other job here' : `${job.others} other jobs here`}</button>
    {/if}
  </span>
{/if}
