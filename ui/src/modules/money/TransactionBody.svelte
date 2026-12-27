<!-- A payment in a dialog. -->
<script lang="ts">
  import type { BodyHost, ItemRead } from '../../lib/modules/types';
  import { useApp } from '../../shell/store.svelte';
  import Detail from './Detail.svelte';
  import { showPayee } from './go';
  import type { MoneyRow, MoneyTransaction } from './types';

  let { read, host }: { read: ItemRead<MoneyTransaction>; host: BodyHost } = $props();
  const app = useApp();

  function away(run: () => void) {
    host.run({ label: '', close: true });
    if (app.screen !== 'money') void app.go('money');
    run();
  }
  const go = (row: MoneyRow) => host.run({ label: '', open: { module: 'money', id: row.id }, within: true });
</script>

{#if read.value}
  <Detail t={read.value} host={host.screen} {go} all={(id, name) => away(() => showPayee(host.screen, id, name))} />
{:else}
  <p class="quiet" role="status">{read.state === 'offline' ? 'That is not in the saved copy.' : (read.reason ?? 'Reading')}</p>
{/if}
