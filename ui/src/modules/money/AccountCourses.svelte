<!--
  What every account held or owed over the period, under the chart: a line each, and Net balance
  first. Pressing one draws it in the chart. The one drawn is current, not pressed: Android gives a
  pressed button no name.
-->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import type { IconName } from '../../lib/design/icons';
  import { type AccountCourse, courses, movedSaid, movedSince, SPARK } from './account-courses';
  import { dayBrief, dayLong } from './format';
  import type { MoneyAnalysis } from './types';

  let {
    analysis,
    today,
    shown,
    draw,
  }: {
    analysis: MoneyAnalysis;
    today: string;
    /** The account the chart draws, nothing for Net balance; null while it draws no balance. */
    shown: string | null;
    draw: (of: string) => void;
  } = $props();

  const all = $derived(courses(analysis));
  const recent = $derived(all.filter((c) => !c.old));
  const groups = $derived(
    [
      { title: '', rows: recent.filter((c) => c.kind === 'net' || c.kind === 'bank') },
      { title: 'Cards, not in net', rows: recent.filter((c) => c.kind === 'card') },
      { title: 'Loans, not in net', rows: recent.filter((c) => c.kind === 'loan') },
      { title: 'Older accounts, not in net', rows: all.filter((c) => c.old) },
    ].filter((g) => g.rows.length),
  );
  const ICONS: Record<AccountCourse['kind'], IconName> = {
    net: 'rising',
    bank: 'bank',
    card: 'card',
    loan: 'house',
  };
  const asOf = (c: AccountCourse) => (c.asOf ? `as of ${dayBrief(c.asOf, today)}` : '');
  function said(c: AccountCourse) {
    return [
      c.name,
      c.spoken,
      c.amount,
      asOf(c),
      c.moved === null ? '' : movedSince(c.moved, dayLong(c.since, today)),
    ]
      .filter(Boolean)
      .join(', ');
  }
</script>

{#if all.length}
  <section class="tx-accounts" aria-label="Balance of each account">
    <header>
      <h2>Balance of each account</h2>
      <span class="sub">On {dayLong(analysis.net.at(-1)!.day, today)}, and the change since the start</span>
    </header>
    <div class="rows">
      {#each groups as g (g.title)}
        {#if g.title}<h3>{g.title}</h3>{/if}
        {#each g.rows as c (c.of)}
          {@const end = [...c.spots].reverse().find((s) => s !== null)}
          <button type="button" class="tx-account {c.kind}" aria-current={shown === c.of ? 'true' : undefined} aria-label="{said(c)}. Show in the chart" onclick={() => draw(c.of)}>
            <span class="tx-btile" class:stone={c.kind === 'card' || c.kind === 'loan'} aria-hidden="true"><Icon name={ICONS[c.kind]} /></span>
            <span class="cn"><b>{c.name}</b>{#if c.ends}{' '}<small>{c.ends}</small>{/if}</span>
            <svg class="spark" viewBox="0 0 {SPARK.width} {SPARK.height}" preserveAspectRatio="none" aria-hidden="true">
              {#each c.lines as r, i (i)}<path class:dash={r.dash} d={r.d} />{/each}
              {#if end}<path class="end" d="M{end.x} {end.y}h0" />{/if}
            </svg>
            <span class="ca"><b>{c.amount}</b>{#if c.asOf}<small>{asOf(c)}</small>{/if}</span>
            <span class="cd">{c.moved === null ? '' : movedSaid(c.moved)}</span>
          </button>
        {/each}
      {/each}
    </div>
  </section>
{/if}
