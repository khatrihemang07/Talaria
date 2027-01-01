<!-- A payment in a dialog. -->
<script lang="ts">
  import type { BodyHost, ItemRead } from '../../lib/modules/types';
  import NotRead from './NotRead.svelte';
  import { useApp } from '../../shell/store.svelte';
  import Detail from './Detail.svelte';
  import { type Other, showPayee } from './go';
  import type { MoneyTransaction } from './types';

  let { read, host }: { read: ItemRead<MoneyTransaction>; host: BodyHost } = $props();
  const app = useApp();

  function away(run: () => void) {
    host.run({ label: '', close: true });
    if (app.screen !== 'money') void app.go('money');
    run();
  }
  const go = ({ id }: Other) => host.run({ label: '', open: { module: 'money', id }, within: true });
</script>

{#if read.value}
  <Detail t={read.value} host={host.screen} {go} all={(id, name) => away(() => showPayee(host.screen, id, name))} {away} />
{:else}
  <NotRead {read} />
{/if}
