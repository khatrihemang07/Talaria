<!-- In the header: what is running, to watch it, and Add links. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import { type ApplyData, NEW } from './adapter';
  import Elapsed from './Elapsed.svelte';
  import { livePanel } from './live';

  let { host }: { host: ScreenHost } = $props();
  const data = $derived(host.data<ApplyData>());
  const now = $derived(data.list?.now ?? null);
  const who = $derived(now ? now.company || now.site : '');
</script>

{#if now && host.off}
  <button type="button" class="lpill" aria-haspopup="dialog" onclick={() => host.panel(livePanel())}>
    <span>Was applying when last seen</span>
  </button>
{:else if now}
  <button type="button" class="lpill" aria-haspopup="dialog" aria-label="Applying to {who}, watch it" onclick={() => host.panel(livePanel())}>
    <span class="pulse" aria-hidden="true"></span><b>{who}</b><Elapsed seconds={now.seconds} readAt={data.readAt} />
  </button>
{:else if data.list?.paused}
  <button type="button" class="lpill" aria-haspopup="dialog" aria-label="The queue is paused, show it" onclick={() => host.panel(livePanel())}>
    <Icon name="pause" /><b>Paused</b>
  </button>
{/if}
<!-- A phone has its own button above the tabs. -->
{#if !host.phone}
  <button type="button" class="ibtn new" id="newbtn" disabled={host.off} onclick={() => host.open(NEW)}><Icon name="plus" /><span>Add links</span></button>
{/if}
