<!-- A card's bills, and when each was paid. No day is said to be due: none is known. -->
<script lang="ts">
  import { dayLong, names, rupees } from './format';
  import type { MoneyBill } from './types';

  let {
    bills,
    today,
    pick,
  }: { bills: MoneyBill[]; today: string; pick: (month: string) => void } = $props();
  const FIRST = 6;
  let all = $state(false);
  const shown = $derived(all ? bills : bills.slice(0, FIRST));
  /** What was left of it went onto a newer bill of a card it lists: nothing of it is open. */
  const passed = (b: MoneyBill) =>
    bills.some((n) => n.day > b.day && n.cards.some((c) => b.cards.includes(c)));
  const stands = (b: MoneyBill) => {
    if (b.amount <= 0) return 'Nothing to pay';
    if (b.paidOn) return `Paid ${dayLong(b.paidOn, today)}`;
    if (!passed(b)) return `${rupees(b.amount - b.paid)} still open`;
    return b.paid > 0 ? `${rupees(b.paid)} paid before the next bill` : 'Went onto the next bill';
  };
</script>

<section class="surface tx-box" aria-label="Bills">
  <header><h3>Bills</h3></header>
  {#each shown as b (`${b.day} ${b.cards.join()}`)}
    <button type="button" class="tx-acline" data-at="bill-{b.day}" onclick={() => pick(b.day.slice(0, 7))}>
      <span class="g">{dayLong(b.day, today)}<small>{names(b.cards)}</small></span>
      <span class="tx-sum"><b>{rupees(b.amount)}</b><small>{stands(b)}</small></span>
    </button>
  {/each}
  {#if bills.length > FIRST}
    <button type="button" class="btn plain" aria-expanded={all} onclick={() => (all = !all)}>{all ? 'Show fewer' : `Show all ${bills.length}`}</button>
  {/if}
</section>
