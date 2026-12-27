<!-- What can be chosen for one job that waits, from its row. -->
<script lang="ts">
  import type { PanelHost } from '../../lib/modules/types';
  import { acts, type ApplyData } from './adapter';
  import ReadyOptions from './ReadyOptions.svelte';
  import { titleOf } from './words';

  let { host, id }: { host: PanelHost; id: string } = $props();
  const row = $derived(host.data<ApplyData>().list?.rows.find((r) => r.id === id));

  function run({ name, input }: { name: string; input: unknown }) {
    host.close();
    void host.act(name, input);
  }
</script>

{#if row}
  <div class="popbody">
    <h3>{titleOf(row)}</h3>
    <ReadyOptions {row} {host} />
    {#if row.state === 'queued'}
      <button type="button" class="opt" data-first disabled={host.off} onclick={() => run(acts.stop(id))}>Move back to Ready</button>
    {:else}
      <button type="button" class="opt" data-first disabled={host.off} onclick={() => run(acts.start([id]))}>{row.again ? 'Start again' : 'Start now'}</button>
    {/if}
    <button type="button" class="opt" onclick={() => { host.close(); host.open(id); }}>Open the job</button>
    <button type="button" class="opt" disabled={host.off} onclick={() => run(acts.remove(id))}>Remove</button>
  </div>
{/if}
