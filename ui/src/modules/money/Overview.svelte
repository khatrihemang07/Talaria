<!-- A month at a glance: what was spent, where it went, and what is beside it. -->
<script lang="ts">
  import { shrinkToFit } from '../../lib/design/fit';
  import Icon from '../../lib/design/Icon.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import type { MoneyData } from './adapter';
  import Chart from './Chart.svelte';
  import Face from './Face.svelte';
  import { aboutRupees, dayShort, monthFull, monthName, plural, rupees, shortMonth } from './format';
  import { goTo, PAYEE, SELECTED, showList } from './go';
  import { lookOf } from './looks';
  import Minis from './Minis.svelte';
  import Tile from './Tile.svelte';
  import type { MoneyShare } from './types';
  import Who from './Who.svelte';

  let { host }: { host: ScreenHost } = $props();
  const data = $derived(host.data<MoneyData>());
  const overview = $derived(data.overview!);
  const categories = $derived(overview.categories);
  const month = $derived(overview.month!);
  const partly = $derived(month.state === 'partly');
  const most = $derived(Math.max(1, ...month.categories.map((c) => c.amount)));
  /** "2026", or where the twelve months cross a year, "Aug 25 to Jul 26". */
  const years = $derived.by(() => {
    const first = overview.columns[0]?.month;
    const last = overview.columns.at(-1)?.month;
    if (!first || !last) return '';
    if (first.slice(0, 4) === last.slice(0, 4)) return first.slice(0, 4);
    const said = (m: string) => `${shortMonth(m)} ${m.slice(2, 4)}`;
    return `${said(first)} to ${said(last)}`;
  });
  const legend = $derived(
    categories.filter((c) => overview.columns.some((col) => col.parts.some((p) => p.category === c.id))),
  );

  const against = (change: number | null) =>
    change === null ? '' : Math.abs(change) < 100 ? 'as usual' : `${aboutRupees(Math.abs(change))} ${change > 0 ? 'more' : 'less'}`;

  const list = (what: Parameters<typeof showList>[1] = {}) =>
    showList(host, { tmonth: month.month, ...what });

  const who = () =>
    host.panel({ kind: 'modal', label: 'Who is this?', component: Who });

  function largest(id: string) {
    host.setDraft(SELECTED, id);
    list();
    if (host.phone) host.open(id);
  }
</script>

{#snippet tile(label: string, value: number, colour: string, icon: import('../../lib/design/icons').IconName, share: MoneyShare | null)}
  <section class="tx-card tx-tile3 surface" style:--c={colour} aria-label={label}>
    <button type="button" class="tl" aria-label="{label}, {rupees(value)}. Show payments" onclick={() => list(share ? { category: share.category } : { direction: 'in' })}>
      <span class="tx-tile" aria-hidden="true"><Icon name={icon} /></span>
      <span>
        <small>{label}</small>
        <b class:in={!share}><span {@attach shrinkToFit}>{!share && value ? '+' : ''}{rupees(value)}</span></b>
      </span>
    </button>
    <Minis name="{label} by month" columns={share ? share.columns : month.moneyInColumns} on={month.month} {colour} pick={(m) => host.setView({ month: m })} />
  </section>
{/snippet}

<div class="tx-over">
  {#if overview.who.count}
    <div class="tx-strip surface">
      <span class="faces" aria-hidden="true">
        {#each overview.who.faces as face (face.id)}<Face {face} {categories} size="s" />{/each}
      </span>
      <span class="grow"><b>{plural(overview.who.count, 'name')} to place</b>, {rupees(overview.who.total)}</span>
      <button type="button" class="btn" aria-haspopup="dialog" onclick={who}>Who is this?</button>
    </div>
  {/if}

  <div class="row1">
    <section class="tx-card tx-main surface" aria-label="Spent in {monthName(month.month)}">
      <div class="figrow">
        <div>
          <h2 class="tx-eyebrow">Spent in {monthName(month.month)}{partly ? ', partly in' : ''}</h2>
          <p class="tx-figure"><span {@attach shrinkToFit}>{rupees(month.spent)}</span></p>
        </div>
        <button type="button" class="btn plain go" onclick={() => list()}>See payments</button>
      </div>
      <p class="why">{month.sentence}</p>
      {#if month.cover}<p class="sub cover">{month.cover}</p>{/if}
      <Chart columns={overview.columns} {categories} selected={month.month} pick={(m) => host.setView({ month: m })} phone={host.phone} />
      <div class="under">
        <div class="tx-keys">
          {#each legend as c (c.id)}
            <button type="button" class="tx-key" style:--c={lookOf(categories, c.id).colour} onclick={() => showList(host, { category: c.id, tmonth: month.month })}>
              <i aria-hidden="true"></i><span>{c.name}</span>
            </button>
          {/each}
        </div>
        <div class="years">
          <button type="button" class="ibtn" aria-label="Year before" title="Year before" disabled={!overview.earlier} onclick={() => host.setView({ until: overview.earlier! })}><Icon name="back" /></button>
          <span class="sub" aria-live="polite">
            {years}
          </span>
          <button type="button" class="ibtn" aria-label="Year after" title="Year after" disabled={!overview.later} onclick={() => host.setView({ until: overview.later! })}><Icon name="chevron" /></button>
        </div>
      </div>
    </section>
    <div class="beside">
      {@render tile('Money in', month.moneyIn, 'var(--money-in)', 'incoming', null)}
      {#each month.beside as share (share.category)}
        {@const look = lookOf(categories, share.category)}
        {@render tile(look.name, share.amount, look.colour, look.icon, share)}
      {/each}
    </div>
  </div>

  <div class="row2">
    <section class="tx-card tx-where surface" aria-label="Where it went">
      <header class="tx-ch">
        <h2>Where it went</h2>
        <span class="sub">{month.change !== null ? 'Compared with a usual month' : monthFull(month.month)}</span>
      </header>
      {#each month.categories as share (share.category)}
        {@const look = lookOf(categories, share.category)}
        <button type="button" class="tx-cat" style:--c={look.colour} onclick={() => list({ category: share.category })}>
          <span class="fill" aria-hidden="true" style:width="{Math.max(0, (share.amount / most) * 100)}%"></span>
          <Tile {categories} id={share.category} />
          <span class="cn"><b>{look.name}</b><small>{plural(share.payments, 'payment')}</small></span>
          <span class="ca">{rupees(share.amount)}</span>
          <span class="cd">{against(share.change)}</span>
        </button>
      {:else}
        <p class="sub">Nothing was spent.</p>
      {/each}
      <div class="total"><span>Spent</span><b>{rupees(month.spent)}</b><span></span></div>
    </section>

    <div class="others">
      {#if month.monthlyOf}
        <section class="tx-card tx-soon surface" aria-label="Every month">
          <header class="tx-ch">
            <h2>Every month</h2>
            <button type="button" class="link" onclick={() => goTo(host, 'monthly')}>All {month.monthlyOf}</button>
          </header>
          <p class="sub seen">{month.monthlySeen} of {month.monthlyOf} seen in {monthName(month.month)}</p>
          {#each month.monthly as m (m.face.id)}
            <button type="button" class="tx-line" onclick={() => { host.setDraft(PAYEE, m.face.id!); goTo(host, 'monthly'); }}>
              <Face face={m.face} {categories} category={m.category} size="s" />
              <span class="grow tx-cut">{m.face.name}</span>
              <span class="tx-amt">{rupees(m.amount)}</span>
              <span class="tx-tick" class:ok={m.seen} role="img" aria-label="{m.seen ? 'Seen' : 'Not seen'} in {monthName(month.month)}">
                {#if m.seen}<Icon name="check" />{/if}
              </span>
            </button>
          {/each}
        </section>
      {/if}
      {#if month.largest.length}
        <section class="tx-card tx-soon surface" aria-label="Largest in {monthName(month.month)}">
          <header class="tx-ch"><h2>Largest in {monthName(month.month)}</h2></header>
          {#each month.largest as row (row.id)}
            <button type="button" class="tx-line tall" onclick={() => largest(row.id)}>
              <Face face={row.face} {categories} category={row.category} />
              <span class="grow">
                <b class="tx-cut">{row.face.name}</b>
                <small class="tx-cut">{dayShort(row.date)} · {lookOf(categories, row.category).name}</small>
              </span>
              <span class="tx-amt">{rupees(row.amount)}</span>
            </button>
          {/each}
        </section>
      {/if}
    </div>
  </div>
</div>
