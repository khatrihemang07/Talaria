<!-- Small columns, a month each: the chosen one strong, a month not all in faint. -->
<script lang="ts">
  import { monthFull, rupees, shortMonth } from './format';
  import { tip } from './tip';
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

  const most = $derived(Math.max(1, ...columns.map((c) => c.amount)));
  const height = (amount: number) => (amount > 0 ? Math.max(6, (amount / most) * 100) : 0);
  const said = (c: MoneyColumn) =>
    c.state === 'none'
      ? `${monthFull(c.month)}, ${none}`
      : `${monthFull(c.month)}, ${rupees(c.amount)}${c.state === 'partly' ? `, ${part}` : ''}`;
</script>

<div class="tx-minis" class:labels style:--c={colour} role="group" aria-label={name}>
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
      <span class="col-bar"><i style:height="{height(c.amount)}%"></i></span>
      {#if labels}<span class="m" aria-hidden="true">{shortMonth(c.month)}</span>{/if}
    </button>
  {/each}
</div>
