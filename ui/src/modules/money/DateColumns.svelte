<!-- One end of a period, as columns of years, months and days. Each press applies at once. -->
<script lang="ts">
  import { untrack } from 'svelte';
  import type { PanelHost } from '../../lib/modules/types';
  import {
    daysIn,
    dayOf,
    type End,
    FIRST_YEAR,
    type Given,
    LAST_YEAR,
    NOT_A_DATE,
    readEnd,
    said,
    spanSaid,
  } from './dates';
  import { shortMonth } from './format';

  let {
    end,
    given,
    from,
    to,
    max = undefined,
    pick,
    host,
  }: {
    end: End;
    /** As it was when opened: the presses here are followed from then on. */
    given: Given | null;
    from: string;
    to: string;
    max?: string;
    pick: (one: Given) => { from: string; to: string; wrong: string };
    host: PanelHost;
  } = $props();

  let now = $state.raw(untrack(() => given));
  let days = $state.raw(untrack(() => ({ from, to, wrong: '' })));
  function choose(one: Given) {
    days = pick(one);
    if (!days.wrong) now = one;
  }

  /** A phone's sheet covers the field behind, so it has one of its own, read by the same rules. */
  function typed(text: string) {
    const one = text.trim() && readEnd(text, host.now.date);
    if (one) choose(one);
    else if (text.trim()) days = { ...days, wrong: NOT_A_DATE };
  }
  const thisYear = $derived(Number(host.now.date.slice(0, 4)));
  const year = $derived(now?.year ?? thisYear);
  /** One year ahead of today, for a period that is to run past it. */
  const years = $derived.by(() => {
    const top = max ? Number(max.slice(0, 4)) : Math.min(thisYear + 1, LAST_YEAR);
    return Array.from({ length: Math.max(top, year) - FIRST_YEAR + 1 }, (_, i) => Math.max(top, year) - i);
  });
  const beyond = (one: Given) => !!max && dayOf(one, 'from') > max;
  const month = $derived(now?.month);
  const inMonth = $derived(Array.from({ length: month ? daysIn(year, month) : 31 }, (_, i) => i + 1));

  /** Arrow keys move within a column, whose buttons are one stop for Tab. */
  function keys(e: KeyboardEvent, across: number) {
    const all = [...(e.currentTarget as HTMLElement).querySelectorAll<HTMLElement>('button:not(:disabled)')];
    const at = all.indexOf(e.target as HTMLElement);
    // Months and days have one wide button above their grid.
    const wide = across > 1 ? 1 : 0;
    const by =
      e.key === 'ArrowRight' ? 1
      : e.key === 'ArrowLeft' ? -1
      : e.key === 'ArrowDown' ? (at < wide ? 1 : across)
      : e.key === 'ArrowUp' ? (at - across < wide ? -at : -across)
      : e.key === 'Home' ? -at
      : e.key === 'End' ? all.length - 1 - at
      : 0;
    if (!by || at < 0) return;
    e.preventDefault();
    all[Math.max(0, Math.min(at + by, all.length - 1))]?.focus();
  }
  const inSight = (node: HTMLElement) => {
    if (node.getAttribute('aria-pressed') === 'true') node.scrollIntoView?.({ block: 'nearest' });
  };
</script>

<div class="tx-ymd">
  {#if host.phone}
    <input class="field" type="text" autocomplete="off" spellcheck="false" aria-label="Type the {end === 'from' ? 'first' : 'last'} day" placeholder="Type it, such as 5 March" value={now ? said(now) : ''} onchange={(e) => typed(e.currentTarget.value)} onkeydown={(e) => e.key === 'Enter' && typed(e.currentTarget.value)} />
  {/if}
  <div class="cols">
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions (keys that move within the buttons) -->
    <div role="group" aria-label="Year" onkeydown={(e) => keys(e, 1)}>
      <h3>Year</h3>
      <div class="tx-years">
        {#each years as y (y)}
          {@const on = now?.year === y}
          <button type="button" aria-pressed={on} tabindex={y === year ? 0 : -1} data-first={y === year || undefined} disabled={beyond({ year: y })} onclick={() => choose({ year: y })} {@attach inSight}>{y}</button>
        {/each}
      </div>
    </div>
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions (keys that move within the buttons) -->
    <div role="group" aria-label="Month" onkeydown={(e) => keys(e, 3)}>
      <h3>Month</h3>
      <div class="tx-months">
        <button type="button" class="whole" aria-pressed={!!now && !month} tabindex={month ? -1 : 0} disabled={beyond({ year })} onclick={() => choose({ year })}>Whole year</button>
        {#each { length: 12 }, i (i)}
          <button type="button" aria-pressed={month === i + 1} tabindex={month === i + 1 ? 0 : -1} disabled={beyond({ year, month: i + 1 })} onclick={() => choose({ year, month: i + 1 })}>{shortMonth(`${year}-${String(i + 1).padStart(2, '0')}`)}</button>
        {/each}
      </div>
    </div>
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions (keys that move within the buttons) -->
    <div role="group" aria-label="Day" onkeydown={(e) => keys(e, 7)}>
      <h3>Day</h3>
      <div class="tx-days">
        <button type="button" class="whole" aria-pressed={!!month && !now?.day} tabindex={now?.day ? -1 : 0} disabled={!month} onclick={() => choose({ year, month })}>Whole month</button>
        {#each inMonth as d (d)}
          <button type="button" aria-pressed={now?.day === d} tabindex={now?.day === d ? 0 : -1} disabled={!month || beyond({ year, month, day: d })} onclick={() => choose({ year, month, day: d })}>{d}</button>
        {/each}
      </div>
    </div>
  </div>
  <div class="under">
    {#if days.wrong}<p class="err" role="alert">{days.wrong}</p>{:else}<p aria-live="polite">{spanSaid(days.from, days.to) || `Choose the ${end === 'from' ? 'first' : 'last'} day.`}</p>{/if}
    <p class="sub">{host.phone ? 'Type or choose' : 'Or type it'}: “may 2026”, “12/6/26”, “2027”. 31 June becomes 30 June.</p>
  </div>
  {#if host.phone}
    <div class="done"><button type="button" class="btn primary" onclick={() => host.close()}>Done</button></div>
  {/if}
</div>
