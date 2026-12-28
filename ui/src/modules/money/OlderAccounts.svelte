<!-- The accounts long silent, in a dialog. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import type { PanelHost } from '../../lib/modules/types';
  import type { MoneyData } from './adapter';
  import BalanceRow from './BalanceRow.svelte';
  import { openAccount } from './go';
  import type { MoneyBalance } from './types';

  let { host }: { host: PanelHost } = $props();
  const balances = $derived(host.data<MoneyData>().balances);

  function open(line: MoneyBalance, anchor: HTMLElement) {
    const day = balances!.day;
    // Asking which card takes this dialog's place by itself.
    if (line.accounts.length === 1) host.close();
    openAccount(host, line, day, anchor);
  }
</script>

<header class="mh">
  <b>Older accounts</b>
  <button type="button" class="ibtn" aria-label="Close" data-first onclick={() => host.close()}><Icon name="close" /></button>
</header>
<div class="tx-older">
  <p class="sub">Their statements stopped more than 60 days before this day, so they are not in net.</p>
  <div class="tx-brows">
    {#each balances?.old ?? [] as line (line.accounts[0]!.id)}
      <BalanceRow {line} today={balances!.today} {open} />
    {/each}
  </div>
</div>
