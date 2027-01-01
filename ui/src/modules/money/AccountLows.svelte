<!-- The lowest a bank account stood in each month. -->
<script lang="ts">
  import Est from './Est.svelte';
  import { approx, monthName, rupees } from './format';
  import type { MoneyLowest } from './types';

  let {
    lowest,
    today,
    pick,
  }: { lowest: MoneyLowest[]; today: string; pick: (month: string) => void } = $props();

  const ordinal = (n: number) => {
    const end = n % 100 > 10 && n % 100 < 14 ? 'th' : (['th', 'st', 'nd', 'rd'][n % 10] ?? 'th');
    return `${n}${end}`;
  };
  const running = (month: string) => month === today.slice(0, 7);
  const named = (month: string) => {
    const name = monthName(month);
    if (running(month)) return `${name} so far`;
    return month.slice(0, 4) === today.slice(0, 4) ? name : `${name} ${month.slice(0, 4)}`;
  };
  /** The middle day of the whole months. */
  const usual = $derived.by(() => {
    const days = lowest.filter((l) => !running(l.month)).map((l) => Number(l.day.slice(8))).sort((a, b) => a - b);
    return days.length > 1 ? `Usually around the ${ordinal(days[Math.floor(days.length / 2)]!)}` : '';
  });
</script>

<section class="surface tx-box" aria-label="Lowest in each month">
  <header>
    <h3>Lowest in each month</h3>
    {#if usual}<span>{usual}</span>{/if}
  </header>
  {#each lowest as l (l.month)}
    <button type="button" class="tx-acline" data-at="low-{l.month}" onclick={() => pick(l.month)}>
      <span class="g">{named(l.month)}<small>on the {ordinal(Number(l.day.slice(8)))}</small></span>
      <b><Est said={approx(rupees(l.amount), l.estimated)} /></b>
    </button>
  {/each}
</section>
