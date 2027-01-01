<!-- What went in and out of one account, month by month. A month narrows the list below. -->
<script lang="ts">
  import { monthFull, rupees, shortMonth } from './format';
  import type { MoneyAccountKind, MoneyAccountMonth, MoneyAverage } from './types';

  let {
    months,
    kind,
    average,
    pick,
  }: {
    months: MoneyAccountMonth[];
    kind: MoneyAccountKind;
    average: MoneyAverage | null;
    pick: (month: string) => void;
  } = $props();

  type Side = { word: string; said: string; of: (m: MoneyAccountMonth) => number; cls: string };
  /** A card's bills and a loan's instalments are the user's own money moved, not money in. */
  const possible = $derived<Side[]>(
    kind === 'card'
      ? [
          { word: 'Paid to the bills', said: 'paid to the bills', of: (m) => m.ownIn, cls: 'in' },
          { word: 'Spent', said: 'spent', of: (m) => m.moneyOut, cls: 'out' },
        ]
      : kind === 'loan'
        ? [{ word: 'Paid', said: 'paid', of: (m) => m.ownIn, cls: 'in' }]
        : [
            { word: 'In', said: 'in', of: (m) => m.moneyIn, cls: 'in' },
            { word: 'Out', said: 'out', of: (m) => m.moneyOut, cls: 'out' },
          ],
  );
  /** A card on a shared bill is paid nothing of its own: what never happened has no key. */
  const sides = $derived(possible.filter((s) => months.some((m) => s.of(m))));
  const most = $derived(Math.max(1, ...months.flatMap((m) => sides.map((s) => s.of(m)))));
  const about = (paise: number) => rupees(Math.round(paise / 10000) * 10000);
  const usual = $derived.by(() => {
    if (!average) return '';
    if (kind === 'card') return `About ${about(average.moneyOut)} spent a month`;
    if (kind === 'loan') return `About ${about(average.ownIn)} paid a month`;
    const sides = [
      average.moneyIn ? `${about(average.moneyIn)} in` : '',
      average.moneyOut ? `${about(average.moneyOut)} out` : '',
    ].filter(Boolean);
    return sides.length ? `About ${sides.join(', ')} a month` : '';
  });
  const own = $derived.by(() => {
    if (kind !== 'bank' || !average) return '';
    if (average.ownOut) return `Moved to your own accounts: ${about(average.ownOut)} a month, not counted`;
    return average.ownIn ? `Moved from your own accounts: ${about(average.ownIn)} a month, not counted` : '';
  });
  const said = (m: MoneyAccountMonth) =>
    `${monthFull(m.month)}${m.part ? ', part of it' : ''}: ${sides.map((s) => `${rupees(s.of(m))} ${s.said}`).join(', ')}. Show payments`;
</script>

<section class="surface tx-box" aria-label="In and out by month">
  <header>
    <h3>In and out by month</h3>
    {#if usual}<span>{usual}</span>{/if}
  </header>
  <div class="tx-bars">
    {#each months as m (m.month)}
      <button type="button" data-at="month-{m.month}" class:part={m.part} aria-label={said(m)} title={said(m).replace('. Show payments', '')} onclick={() => pick(m.month)}>
        <span class="plot" aria-hidden="true">
          {#each sides as s (s.word)}<i class={s.cls} style:height="{Math.max(0, s.of(m) / most) * 100}%"></i>{/each}
        </span>
        <span class="m" aria-hidden="true">{shortMonth(m.month).slice(0, 1)}</span>
      </button>
    {/each}
  </div>
  <p class="tx-barkey">
    {#each sides as s (s.word)}<span><i class={s.cls} aria-hidden="true"></i>{s.word}</span>{/each}
    {#if own}<span class="own">{own}</span>{/if}
  </p>
</section>
