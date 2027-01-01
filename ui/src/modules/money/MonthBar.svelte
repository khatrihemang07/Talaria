<!-- The month of the days in view: what it came to, and the way to any other. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import { monthFull, plural, rupees } from './format';
  import MonthMenu from './MonthMenu.svelte';
  import type { MoneyListMonth } from './types';

  let {
    host,
    months,
    month,
    choose,
    select,
  }: {
    host: ScreenHost;
    /** Newest first. */
    months: MoneyListMonth[];
    month: string;
    choose: (month: string) => void;
    /** On touch, where ticking is a mode. */
    select: (() => void) | null;
  } = $props();

  const at = $derived(Math.max(0, months.findIndex((m) => m.month === month)));
  const shown = $derived(months[at]!);
  const newer = $derived(months[at - 1]?.month);
  const older = $derived(months[at + 1]?.month);

  const all = (anchor: HTMLElement) =>
    host.panel(
      { kind: 'menu', label: 'Months', width: 420, component: MonthMenu, props: { months, value: shown.month, choose } },
      anchor,
    );
</script>

<div class="tx-month" role="group" aria-label="Month">
  <button type="button" class="tx-monthname" aria-haspopup="dialog" onclick={(e) => all(e.currentTarget)}>
    <span>{monthFull(shown.month)}</span><Icon name="down" />
  </button>
  <button type="button" class="ibtn" aria-label="Newer month" title="Newer month" aria-disabled={!newer} onclick={() => newer && choose(newer)}><Icon name="up" /></button>
  <button type="button" class="ibtn" aria-label="Older month" title="Older month" aria-disabled={!older} onclick={() => older && choose(older)}><Icon name="down" /></button>
  <p class="tx-monthsum">
    <!-- A loan's own list has nothing that counts as spent. -->
    {#if shown.spent}<span><b>{rupees(shown.spent)}</b> spent</span>{/if}
    {#if shown.moneyIn}<span class="in"><b>{rupees(shown.moneyIn)}</b> in</span>{/if}
    <span>{plural(shown.count, 'payment')}</span>
    {#if select}<button type="button" class="link" onclick={select}>Select</button>{/if}
  </p>
</div>
