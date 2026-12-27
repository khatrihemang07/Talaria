<!--
  What was spent, a column a month and a colour a category, with what was usual before the month
  shown. Pressing a column opens its month.
-->
<script lang="ts">
  import { monthFull, plural, rupees, shortMonth } from './format';
  import { lookOf } from './looks';
  import { tip, type Tip } from './tip';
  import type { MoneyCategory, MoneyStack } from './types';

  let {
    columns,
    categories,
    selected,
    pick,
  }: {
    columns: MoneyStack[];
    categories: MoneyCategory[];
    selected: string | null;
    pick: (month: string) => void;
  } = $props();

  const usual = $derived(columns.find((c) => c.month === selected)?.usual ?? null);
  const most = $derived(Math.max(1, usual ?? 0, ...columns.map((c) => c.spent)));
  const share = (amount: number) => (amount / most) * 100;

  function said(c: MoneyStack): string {
    if (c.state === 'none') return `${monthFull(c.month)}, no statements`;
    const part = c.state === 'partly' ? ', partly in' : '';
    return `${monthFull(c.month)}, spent ${rupees(c.spent)}${part}`;
  }

  function about(c: MoneyStack): Tip {
    const parts = [...c.parts].sort((a, b) => b.amount - a.amount);
    const rest = parts.slice(4);
    const rows = parts.slice(0, 4).map((p) => {
      const look = lookOf(categories, p.category);
      return { name: look.name, value: rupees(p.amount), colour: look.colour };
    });
    return {
      title: monthFull(c.month) + (c.state === 'partly' ? ', partly in' : ''),
      value: c.state === 'none' ? 'No statements' : `${rupees(c.spent)} spent`,
      rows: rest.length
        ? [...rows, { name: plural(rest.length, 'more category', 'more categories'), value: '', colour: '' }]
        : rows,
    };
  }

  let scroller = $state<HTMLElement>();
  // Where the chart is wider than its room, the month shown is in view.
  $effect(() => {
    void [selected, columns];
    const on = scroller?.querySelector<HTMLElement>('.on');
    if (!scroller || !on || scroller.scrollWidth <= scroller.clientWidth) return;
    scroller.scrollLeft = on.offsetLeft - (scroller.clientWidth - on.offsetWidth) / 2;
  });
  const current = $derived(
    columns.find((c) => c.month === selected)?.month ?? [...columns].reverse().find((c) => c.state !== 'none')?.month,
  );
</script>

<div class="tx-chart" class:usual={usual !== null}>
  <div class="scroll" bind:this={scroller}>
    <div class="cols" role="group" aria-label="Spent in each month, by category">
      {#each columns as c (c.month)}
        {@const on = c.month === selected}
        <button
          type="button"
          class="col"
          class:on
          class:part={c.state === 'partly'}
          aria-label={said(c)}
          aria-pressed={c.state === 'none' ? undefined : on}
          aria-disabled={c.state === 'none' || undefined}
          tabindex={c.month === current ? 0 : -1}
          onclick={() => c.state !== 'none' && pick(c.month)}
          onkeydown={(e) => {
            const by = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0;
            if (!by) return;
            e.preventDefault();
            const next = by > 0 ? e.currentTarget.nextElementSibling : e.currentTarget.previousElementSibling;
            (next as HTMLElement | null)?.focus();
          }}
          {@attach tip(() => about(c))}
        >
          <span class="plot" aria-hidden="true">
            <span class="stack" style:height="{share(c.spent)}%">
              {#each c.parts as p (p.category)}
                <i style:flex-grow={p.amount} style:background={lookOf(categories, p.category).colour}></i>
              {/each}
            </span>
            {#if on && c.spent}<span class="value" style:bottom="{share(c.spent)}%">{rupees(c.spent)}</span>{/if}
          </span>
          <span class="m" aria-hidden="true">{shortMonth(c.month)}</span>
          <span class="part-note" aria-hidden="true">{c.state === 'partly' ? 'partly in' : ''}</span>
        </button>
      {/each}
    </div>
  </div>
  {#if usual !== null}
    <div class="line" style:--at={share(usual) / 100}>
      <span><span>Usual</span> <b>{rupees(usual)}</b></span>
    </div>
  {/if}
</div>
