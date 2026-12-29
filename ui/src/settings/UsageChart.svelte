<!--
  AI use by day, or by month over a long time: a column each, stacked by module. Each column says
  itself in words; one is a tab stop, and the arrows walk the rest.
-->
<script lang="ts">
  import type { AiUsageDay } from '../lib/client/bindings';
  import Segmented from '../lib/design/Segmented.svelte';
  import { tick } from 'svelte';
  import { longDate } from '../shell/dates';
  import { useApp } from '../shell/store.svelte';
  import { capital } from '../shell/words';
  import { showTip, type Tip, tip } from '../lib/tip';
  import { type Column, chartColumns, columnWidth, count, money, type Part } from './ai-usage';

  let { days, period }: { days: AiUsageDay[]; period: 'month' | 'all' } = $props();

  const app = useApp();
  const MEASURES = [
    { value: 'usd', label: 'Cost' },
    { value: 'tokens', label: 'Tokens' },
  ];
  let measure = $state<'usd' | 'tokens'>('usd');
  const chart = $derived(chartColumns(days, period, app.now.date));
  const of = (part: Part) => part[measure] ?? 0;
  const sum = (column: Column) => column.parts.reduce((all, p) => all + of(p), 0);
  const most = $derived(Math.max(0, ...chart.columns.map(sum)));
  const amount = (n: number) => (measure === 'usd' ? money(n) : count(n));

  /** The modules drawn, in the order they are shown everywhere. */
  const order = (module: string | null) => {
    const at = app.modules.findIndex((m) => m.id === module);
    return at < 0 ? app.modules.length : at;
  };
  const sorted = (parts: Part[]) => [...parts].sort((a, b) => order(a.module) - order(b.module));
  const modules = $derived(
    sorted(
      chart.columns
        .flatMap((c) => c.parts)
        .filter((p, i, all) => all.findIndex((q) => q.module === p.module) === i),
    ),
  );
  /**
   * A series colour by the module's place among all of them, so that it stays the same whichever
   * are drawn. Grey for Talaria's own requests, and past the four there are colours for.
   */
  const SERIES = 4;
  const colour = (module: string | null) => {
    const at = app.modules.findIndex((m) => m.id === module);
    return at >= 0 && at < SERIES ? `var(--use-${at + 1})` : 'var(--use-own)';
  };

  const month = (key: string, options: Intl.DateTimeFormatOptions) =>
    new Intl.DateTimeFormat('en-GB', { ...options, timeZone: 'UTC' }).format(new Date(`${key}-01T00:00:00Z`));
  const named = (key: string) =>
    chart.monthly ? month(key, { month: 'long', year: 'numeric' }) : longDate(key);
  const short = (key: string) =>
    chart.monthly ? month(key, { month: 'short' }) : String(Number(key.slice(8)));
  /** The month under its first day, or the year under its first month. */
  const under = (key: string, i: number) => {
    if (chart.monthly) return i === 0 || key.endsWith('-01') ? key.slice(0, 4) : '';
    return i === 0 || key.endsWith('-01') ? month(key.slice(0, 7), { month: 'short' }) : '';
  };

  /** The months drawn, said above: the labels under them may have been slid out of sight. */
  const span = $derived.by(() => {
    const ends = [chart.columns[0]?.key, chart.columns.at(-1)?.key].map((k) => k?.slice(0, 7) ?? '');
    const years = chart.monthly || ends[0]!.slice(0, 4) !== ends[1]!.slice(0, 4);
    const [from, to] = ends.map((k) =>
      k ? month(k, { month: 'long', ...(years && !chart.monthly ? { year: 'numeric' } : {}) }) : '',
    );
    // A monthly chart of one month names it with the most.
    return from === to ? (chart.monthly && most ? '' : from) : `${from} to ${to}`;
  });
  /** When the most was, the newest of equals: its column may be out of sight. */
  const top = $derived([...chart.columns].reverse().find((c) => sum(c) === most)?.key ?? '');
  const when = (key: string) => {
    if (!chart.monthly)
      return `on ${new Intl.DateTimeFormat('en-GB', { day: 'numeric', month: 'long', timeZone: 'UTC' }).format(new Date(`${key}T00:00:00Z`))}`;
    const years = chart.columns[0]!.key.slice(0, 4) !== chart.columns.at(-1)!.key.slice(0, 4);
    return `in ${month(key, { month: 'long', ...(years ? { year: 'numeric' } : {}) })}`;
  };
  const scale = $derived(
    most
      ? `Most in a ${chart.monthly ? 'month' : 'day'}: ${amount(most)}, ${when(top)}`
      : 'Nothing known to draw.',
  );

  const known = (column: Column) => column.parts.filter((p) => p[measure] !== null);
  function total(column: Column): string {
    if (!column.parts.length) return 'no requests';
    if (!known(column).length) return measure === 'usd' ? 'cost not known' : 'tokens not reported';
    return measure === 'usd' ? money(sum(column)) : `${count(sum(column))} tokens`;
  }
  const unknown = (column: Column) =>
    measure === 'usd' && known(column).length
      ? column.parts.reduce((all, p) => all + p.noCost, 0)
      : 0;

  function said(column: Column): string {
    const parts = sorted(known(column)).map((p) => `${p.name} ${amount(of(p))}`);
    const rest = unknown(column);
    return [
      `${named(column.key)}, ${total(column)}`,
      parts.length ? `: ${parts.join(', ')}` : '',
      rest ? `, ${rest} with no known cost` : '',
    ].join('');
  }

  function about(column: Column): Tip {
    const rest = unknown(column);
    return {
      title: named(column.key),
      value: capital(total(column)),
      rows: [
        ...sorted(known(column)).map((p) => ({ name: p.name, value: amount(of(p)), colour: colour(p.module) })),
        ...(rest ? [{ name: `${rest} with no known cost`, value: '' }] : []),
      ],
    };
  }

  /** The column that is the chart's tab stop: the one last focused, else the newest with anything. */
  let focused = $state('');
  const current = $derived(
    chart.columns.some((c) => c.key === focused)
      ? focused
      : ([...chart.columns].reverse().find((c) => c.parts.length) ?? chart.columns.at(-1))?.key,
  );
  function walk(event: KeyboardEvent & { currentTarget: HTMLElement }) {
    const at = event.currentTarget;
    const to = {
      ArrowRight: at.nextElementSibling,
      ArrowLeft: at.previousElementSibling,
      Home: at.parentElement?.firstElementChild,
      End: at.parentElement?.lastElementChild,
    }[event.key];
    if (to === undefined) return;
    event.preventDefault();
    (to as HTMLElement | null)?.focus();
  }

  let scroller = $state<HTMLElement>();
  let cols = $state<HTMLElement>();
  let room = $state(0);
  const least = $derived(Math.round((chart.monthly ? 34 : 18) * app.zoom));
  let wide = $state<number | null>(null);
  $effect(() => {
    void app.mode;
    // The stylesheet says how wide a touch target is, and when one is wanted.
    const touch = cols ? Number.parseFloat(getComputedStyle(cols).getPropertyValue('--touch')) || 0 : 0;
    wide = columnWidth({ room, least: Math.max(least, touch), count: chart.columns.length });
  });
  // Where they do not all fit, the newest are in sight, once the columns have their width.
  $effect(() => {
    void [chart, wide];
    const element = scroller;
    if (element) void tick().then(() => (element.scrollLeft = element.scrollWidth));
  });
  const what = $derived(`${measure === 'usd' ? 'Cost' : 'Tokens'} by ${chart.monthly ? 'month' : 'day'} and module`);
</script>

<div class="use-chart">
  <Segmented label="Chart shows" options={MEASURES} value={measure} onchange={(v) => (measure = v as 'usd' | 'tokens')} />
  <p class="sub said">{span ? `${span} · ${scale}` : scale}</p>
  <div class="scroll" bind:this={scroller} bind:clientWidth={room}>
    <div class="cols" role="group" aria-label={what} bind:this={cols} style:--least="{least}px" style:grid-auto-columns={wide ? `${wide}px` : null}>
      {#each chart.columns as c, i (c.key)}
        {@const all = sum(c)}
        <button
          type="button"
          class="col"
          aria-label={said(c)}
          tabindex={c.key === current ? 0 : -1}
          onfocus={() => (focused = c.key)}
          onclick={(e) => showTip(e.currentTarget, about(c))}
          onkeydown={walk}
          {@attach tip(() => about(c))}
        >
          <span class="plot" aria-hidden="true">
            {#if all > 0}
              <span class="stack" style:height="{(all / most) * 100}%">
                {#each sorted(c.parts).filter(of) as p (p.module)}
                  <i style:flex-grow={(of(p) / all) * 100} style:background={colour(p.module)}></i>
                {/each}
              </span>
            {:else if c.parts.length}
              <!-- Used, though no amount is known, or it came to nothing. -->
              <span class="stack stub"></span>
            {/if}
          </span>
          <span class="m" aria-hidden="true">{short(c.key)}</span>
          <span class="m" aria-hidden="true">{under(c.key, i) || '\u00a0'}</span>
        </button>
      {/each}
    </div>
  </div>
  <ul class="keys-of" aria-label="Modules">
    {#each modules as m (m.module)}
      <li><i aria-hidden="true" style:background={colour(m.module)}></i>{m.name}</li>
    {/each}
  </ul>
</div>
