<!-- Every month of the list, newest first, each with a small bar of what was spent. -->
<script lang="ts">
  import type { PanelHost } from '../../lib/modules/types';
  import { monthFull, rupees } from './format';
  import type { MoneyListMonth } from './types';

  let {
    months,
    value,
    choose,
    host,
  }: {
    months: MoneyListMonth[];
    value: string;
    choose: (month: string) => void;
    host: PanelHost;
  } = $props();

  const most = $derived(Math.max(1, ...months.map((m) => m.spent)));
</script>

<h2 class="tx-choices-title">Months</h2>
<div class="tx-choices tx-months">
  {#each months as m (m.month)}
    <button
      type="button"
      class="nav"
      aria-pressed={m.month === value}
      data-first={m.month === value || undefined}
      onclick={() => {
        host.close();
        choose(m.month);
      }}
    >
      <span class="lbl">{monthFull(m.month)}</span>
      <span class="bar" aria-hidden="true"><i style:width="{(Math.max(0, m.spent) / most) * 100}%"></i></span>
      <span class="tx-amt">{rupees(m.spent)}</span>
    </button>
  {/each}
</div>
<p class="sub">Spent in each month.</p>
