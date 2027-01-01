<!--
  What was spent, a column a month and a colour a category. Pressing a column opens its month,
  and a category in the keys its payments.
-->
<script lang="ts">
  import { tick } from 'svelte';
  import { tip, type Tip } from '../../lib/tip';
  import { useApp } from '../../shell/store.svelte';
  import { shortAmount } from './chart-line';
  import { monthFull, plural, rupees, shortMonth } from './format';
  import { lookOf } from './looks';
  import type { MoneyCategory, MoneyFlow } from './types';

  let {
    months,
    categories,
    today,
    open,
    show,
  }: {
    months: MoneyFlow[];
    categories: MoneyCategory[];
    today: string;
    /** A month pressed, `2026-11`. */
    open: (month: string) => void;
    /** A category pressed in the keys. */
    show: (category: string) => void;
  } = $props();

  const most = $derived(Math.max(1, ...months.map((m) => m.spent)));
  const keys = $derived(
    categories.filter((c) => months.some((m) => m.parts.some((p) => p.category === c.id))),
  );
  const current = $derived([...months].reverse().find((m) => m.state !== 'none')?.month);
  const note = (m: MoneyFlow) =>
    m.month === today.slice(0, 7) ? 'so far' : m.state === 'partly' ? 'partly in' : '';
  const noted = $derived(months.some(note));

  function said(m: MoneyFlow): string {
    const name = monthFull(m.month!);
    if (m.state === 'none') return `${name}, no statements`;
    return `${name}, spent ${rupees(m.spent)}${note(m) ? `, ${note(m)}` : ''}`;
  }
  function about(m: MoneyFlow): Tip {
    const parts = [...m.parts].sort((a, b) => b.amount - a.amount);
    const rest = parts.length - 4;
    const rows = parts.slice(0, 4).map((p) => {
      const look = lookOf(categories, p.category);
      return { name: look.name, value: rupees(p.amount), colour: look.colour };
    });
    if (rest > 0)
      rows.push({ name: plural(rest, 'more category', 'more categories'), value: '', colour: '' });
    return {
      title: monthFull(m.month!) + (note(m) ? `, ${note(m)}` : ''),
      value: m.state === 'none' ? 'No statements' : `${rupees(m.spent)} spent`,
      rows,
    };
  }

  const app = useApp();
  let scroller = $state<HTMLElement>();
  let room = $state(0);
  /** Large words need wider columns, and leave no room for figures over them. */
  const large = $derived(app.zoom >= 1.5);
  /** As wide as the figure over a column, such as `₹2.14L`, or that of the first in view is cut. */
  const least = $derived(Math.round(46 * Math.max(1, app.zoom)));
  const GAP = 4;
  /** More months than fit slide, and start at the newest. */
  const slides = $derived(!!room && months.length * least > room);
  /** Whole columns in view, so that none starts half way behind the edge. */
  const fit = $derived(Math.max(1, Math.floor((room + GAP) / (least + GAP))));
  const wide = $derived((room - (fit - 1) * GAP) / fit);
  const span = $derived(`${months[0]?.month} ${months.length}`);
  $effect(() => {
    void [span, slides];
    const element = scroller;
    if (element && slides) void tick().then(() => (element.scrollLeft = element.scrollWidth));
  });

  function arrows(e: KeyboardEvent) {
    const by = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0;
    if (!by) return;
    e.preventDefault();
    const here = e.currentTarget as HTMLElement;
    const next = by > 0 ? here.nextElementSibling : here.previousElementSibling;
    (next as HTMLElement | null)?.focus();
  }
</script>

<div class="tx-chart" class:large>
  <div class="scroll" bind:this={scroller} bind:clientWidth={room}>
    <div class="cols" role="group" aria-label="Spent in each month, by category" style:grid-template-columns="repeat({months.length}, {slides ? `${wide}px` : 'minmax(0, 1fr)'})">
      {#each months as m (m.month)}
        <button
          type="button"
          class="col"
          class:part={!!note(m)}
          aria-label={said(m)}
          aria-disabled={m.state === 'none' || undefined}
          tabindex={m.month === current ? 0 : -1}
          onclick={() => m.state !== 'none' && open(m.month!)}
          onkeydown={arrows}
          {@attach tip(() => about(m))}
        >
          <span class="plot" aria-hidden="true">
            <span class="stack" style:height="{(Math.max(0, m.spent) / most) * 100}%">
              {#each m.parts as p (p.category)}
                <i style:flex-grow={p.amount} style:background={lookOf(categories, p.category).colour}></i>
              {/each}
            </span>
            {#if m.state !== 'none' && !large && months.length <= 24}
              <span class="value" style:bottom="{(Math.max(0, m.spent) / most) * 100}%">{shortAmount(m.spent)}</span>
            {/if}
          </span>
          <span class="m" aria-hidden="true">{shortMonth(m.month!)}{#if m.month!.endsWith('-01')}<small>{m.month!.slice(0, 4)}</small>{/if}</span>
          {#if noted}<span class="part-note" aria-hidden="true">{note(m)}</span>{/if}
        </button>
      {/each}
    </div>
  </div>
  <div class="tx-keys">
    {#each keys as c (c.id)}
      <button type="button" class="tx-key" data-at="key-{c.id}" style:--c={lookOf(categories, c.id).colour} onclick={() => show(c.id)}>
        <i aria-hidden="true"></i><span>{c.name}</span>
      </button>
    {/each}
  </div>
</div>
