<!-- A payee in a dialog. -->
<script lang="ts">
  import type { BodyHost, ItemRead } from '../../lib/modules/types';
  import { useApp } from '../../shell/store.svelte';
  import { showPayee } from './go';
  import PayeeDetail from './PayeeDetail.svelte';
  import type { MoneyPayee, MoneyRow } from './types';

  let { read, host }: { read: ItemRead<MoneyPayee>; host: BodyHost } = $props();
  const app = useApp();
  const go = (row: MoneyRow) => host.run({ label: '', open: { module: 'money', id: row.id }, within: true });

  function all(id: string, name: string) {
    host.run({ label: '', close: true });
    if (app.screen !== 'money') void app.go('money');
    showPayee(host.screen, id, name);
  }
</script>

{#if read.value}
  <PayeeDetail payee={read.value} host={host.screen} {go} {all} />
{:else}
  <p class="quiet" role="status">{read.state === 'offline' ? 'That is not in the saved copy.' : (read.reason ?? 'Reading')}</p>
{/if}
