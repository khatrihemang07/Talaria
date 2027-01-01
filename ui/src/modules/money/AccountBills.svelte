<!-- A card's bills, and when each was paid. No day is said to be due: none is known. -->
<script lang="ts">
  import { dayLong, names, rupees } from './format';
  import type { MoneyBill } from './types';

  let {
    bills,
    today,
    pick,
  }: { bills: MoneyBill[]; today: string; pick: (month: string) => void } = $props();
  const state = (b: MoneyBill) => {
    if (b.amount <= 0) return 'Nothing to pay';
    if (b.paidOn) return `Paid ${dayLong(b.paidOn, today)}`;
    return `${rupees(b.amount - b.paid)} still open`;
  };
</script>

<section class="surface tx-box" aria-label="Bills">
  <header><h3>Bills</h3></header>
  {#each bills as b (`${b.day} ${b.cards.join()}`)}
    <button type="button" class="tx-acline" onclick={() => pick(b.day.slice(0, 7))}>
      <span class="g">{dayLong(b.day, today)}<small>{names(b.cards)}</small></span>
      <span class="tx-sum"><b>{rupees(b.amount)}</b><small>{state(b)}</small></span>
    </button>
  {/each}
</section>
