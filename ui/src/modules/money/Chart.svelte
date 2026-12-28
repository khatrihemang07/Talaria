<!--
  What was spent, a column a month and a colour a category, with what was usual before the month
  shown. Pressing a column opens its month.
-->
<script lang="ts">
  import { tick } from 'svelte';
  import { useApp } from '../../shell/store.svelte';
  import { chartPlace, labelShift } from './chart-place';
  import { aboutRupees, monthFull, plural, rupees, shortMonth } from './format';
  import { lookOf } from './looks';
  import { tip, type Tip } from '../../lib/tip';
  import type { MoneyCategory, MoneyStack } from './types';

  let {
    columns,
    categories,
    selected,
    pick,
    phone = false,
  }: {
    columns: MoneyStack[];
    categories: MoneyCategory[];
    selected: string | null;
    pick: (month: string) => void;
    phone?: boolean;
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
  let room = $state(0);
  const app = useApp();
  /** Large words need wider columns, and leave no room for figures among them. */
  const large = $derived(app.zoom >= 1.5);
  const least = $derived(
    Math.max(phone ? 48 : 28, Math.round((large ? 34 : 26) * app.zoom)),
  );
  /** How many whole columns fit. With fewer than twelve the chart slides. */
  const fit = $derived(room ? Math.max(1, Math.floor(room / least)) : 12);
  const slides = $derived(fit < 12);
  const wide = $derived(room ? room / Math.min(fit, 12) : 56);
  /** What the chart was last placed for: another year, or other room. */
  let placed = '';
  $effect(() => {
    if (!scroller || !slides) return;
    const at = columns.findIndex((c) => c.month === selected);
    const of = `${columns[0]?.month} ${fit}`;
    const place = { fit, wide, month: at < 0 ? 11 : at };
    const element = scroller;
    // Once the columns have their width, or there would be nowhere to scroll to.
    void tick().then(() => {
      const fresh = of !== placed;
      placed = of;
      element.scrollLeft = chartPlace({ ...place, scrolled: element.scrollLeft, fresh });
    });
  });
  /** The label over the chosen column stays whole at both edges, however the chart stands. */
  function keepWhole() {
    const label = scroller?.querySelector<HTMLElement>('.value');
    const column = label?.closest<HTMLElement>('.col');
    if (!scroller || !label || !column) return;
    const shift = labelShift({
      centre: column.offsetLeft + column.offsetWidth / 2,
      width: label.offsetWidth,
      from: scroller.scrollLeft,
      to: scroller.scrollLeft + scroller.clientWidth,
    });
    label.style.setProperty('--shift', `${shift}px`);
  }
  $effect(() => {
    // What moves it or changes its size; a scroll says so itself.
    void [columns, selected, wide, room, app.zoom, app.textSize];
    void tick().then(keepWhole);
  });
  const partly = $derived(columns.some((c) => c.state === 'partly'));
  const current = $derived(
    columns.find((c) => c.month === selected)?.month ?? [...columns].reverse().find((c) => c.state !== 'none')?.month,
  );
</script>

<div class="tx-chart" class:large>
  <div class="scroll" class:slides bind:this={scroller} bind:clientWidth={room} onscroll={keepWhole}>
    <div class="cols" role="group" aria-label="Spent in each month, by category" style:grid-template-columns={slides ? `repeat(12, ${wide}px)` : null}>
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
            {#if usual !== null}<span class="usual" style:bottom="{share(usual)}%"></span>{/if}
            <span class="stack" style:height="{share(c.spent)}%">
              {#each c.parts as p (p.category)}
                <i style:flex-grow={p.amount} style:background={lookOf(categories, p.category).colour}></i>
              {/each}
            </span>
            {#if on && c.spent && !large}<span class="value" style:bottom="{share(c.spent)}%">{rupees(c.spent)}</span>{/if}
          </span>
          <span class="m" aria-hidden="true">{shortMonth(c.month)}</span>
          <span class="part-note" class:none={c.state !== 'partly'} aria-hidden="true">{partly ? 'partly in' : ''}</span>
        </button>
      {/each}
    </div>
  </div>
  {#if usual !== null && !large}
    <!-- A column of its own, built as the others are, so its words stand at the line's height. -->
    <div class="side">
      <span class="plot"><span class="word" style:bottom="{share(usual)}%"><span>Usual</span> <b>{aboutRupees(usual)}</b></span></span>
      <span class="m" aria-hidden="true">&nbsp;</span>
      <span class="part-note none" aria-hidden="true">{partly ? 'partly in' : ''}</span>
    </div>
  {/if}
</div>
{#if usual !== null && large}
  <p class="sub">Usual, the dashed line: {aboutRupees(usual)}</p>
{/if}
