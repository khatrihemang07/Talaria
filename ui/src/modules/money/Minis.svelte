<!-- Small columns, a month each: the chosen one strong, a month not all in faint. -->
<script lang="ts">
  import { monthFull, rupees, shortMonth } from './format';
  import { tip } from '../../lib/tip';
  import type { MoneyColumn } from './types';

  let {
    name,
    columns,
    on = null,
    colour,
    labels = false,
    part = 'partly in',
    none = 'no statements',
    pick = undefined,
  }: {
    name: string;
    columns: MoneyColumn[];
    on?: string | null;
    colour: string;
    labels?: boolean;
    /** What a month not all in, and one with nothing, are said to be. */
    part?: string;
    none?: string;
    pick?: (month: string) => void;
  } = $props();

  const most = $derived(Math.max(0, ...columns.map((c) => c.amount)));
  /** How far below nothing the lowest goes: the line for nothing then stands that far up. */
  const deepest = $derived(Math.max(0, ...columns.map((c) => -c.amount)));
  const all = $derived(most + deepest || 1);
  const zero = $derived((deepest / all) * 100);
  const height = (amount: number) =>
    amount ? Math.max(6, (Math.abs(amount) / all) * 100) : 0;
  const said = (c: MoneyColumn) =>
    c.state === 'none'
      ? `${monthFull(c.month)}, ${none}`
      : `${monthFull(c.month)}, ${rupees(c.amount)}${c.amount < 0 ? ', below zero' : ''}${c.state === 'partly' ? `, ${part}` : ''}`;

  /** The least room between one name and the next. */
  const GAP = 3;
  /**
   * Whole names where each has its gap, else every month's first letter. Measured: Android draws
   * words larger than CSS reckons.
   */
  function namesFit(chart: HTMLElement) {
    if (!labels || !columns.length) return;
    const names = [...chart.querySelectorAll<HTMLElement>('.m > span')];
    const run = () => {
      const room = chart.clientWidth / names.length;
      chart.classList.toggle('initials', room > 0 && names.some((n) => n.offsetWidth + GAP > room));
    };
    run();
    if (typeof ResizeObserver === 'undefined') return;
    const sizes = new ResizeObserver(run);
    for (const element of [chart, ...names]) sizes.observe(element);
    return () => sizes.disconnect();
  }
</script>

<div class="tx-minis" class:labels style:--c={colour} role="group" aria-label={name} {@attach namesFit}>
  {#each columns as c (c.month)}
    {@const still = !pick || c.state === 'none'}
    <button
      type="button"
      class="tx-mini"
      class:on={c.month === on}
      class:part={c.state === 'partly'}
      class:still
      aria-label={said(c)}
      aria-pressed={still ? undefined : c.month === on}
      tabindex={c.month === (on ?? columns.at(-1)?.month) ? 0 : -1}
      onclick={() => !still && pick?.(c.month)}
      onkeydown={(e) => {
        const by = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0;
        if (!by) return;
        e.preventDefault();
        e.stopPropagation();
        const next = by > 0 ? e.currentTarget.nextElementSibling : e.currentTarget.previousElementSibling;
        (next as HTMLElement | null)?.focus();
      }}
      {@attach tip(() => ({
        title: monthFull(c.month) + (c.state === 'partly' ? `, ${part}` : ''),
        value: c.state === 'none' ? none.charAt(0).toUpperCase() + none.slice(1) : rupees(c.amount),
      }))}
    >
      <span class="col-bar">
        {#if deepest}<span class="zero" style:bottom="{zero}%"></span>{/if}
        <i class:under={c.amount < 0} style:height="{height(c.amount)}%" style:bottom="{c.amount < 0 ? Math.max(0, zero - height(c.amount)) : zero}%"></i>
      </span>
      {#if labels}<span class="m" data-initial={shortMonth(c.month).charAt(0)} aria-hidden="true"><span>{shortMonth(c.month)}</span></span>{/if}
    </button>
  {/each}
</div>
