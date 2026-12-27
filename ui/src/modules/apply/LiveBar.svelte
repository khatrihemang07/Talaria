<!-- The running job, seen from any other screen: watch it, or stop it. -->
<script lang="ts">
  import type { ScreenHost } from '../../lib/modules/types';
  import type { ApplyData } from './adapter';
  import Elapsed from './Elapsed.svelte';
  import { livePanel, stopJob } from './live';
  import { jobName } from './words';

  let { host }: { host: ScreenHost } = $props();
  const data = $derived(host.data<ApplyData>());
  const now = $derived(data.list?.now ?? null);
  const name = $derived(now ? jobName(now) : '');
</script>

{#if now && !host.off}
  <div class="nowbar">
    <button type="button" class="nowopen" aria-haspopup="dialog" aria-label="Watch {name}" onclick={() => host.panel(livePanel())}>
      <span class="pulse" aria-hidden="true"></span>
      <span class="txt"><span class="ti">{name}</span><span class="sub">{now.line}</span></span>
      <Elapsed seconds={now.seconds} readAt={data.readAt} />
    </button>
    <button type="button" class="btn" disabled={host.off} onclick={() => stopJob(host, now.id)}>Stop</button>
  </div>
{/if}
