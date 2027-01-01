<!--
  What is spent and had: a period, its four figures, one chart, the categories, who was paid the
  most and the largest payments. Then what goes out every month, and the line that sorts payees.
-->
<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { shrinkToFit } from '../../lib/design/fit';
  import Icon from '../../lib/design/Icon.svelte';
  import Segmented from '../../lib/design/Segmented.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import { useApp } from '../../shell/store.svelte';
  import type { MoneyData } from './adapter';
  import { changeSaid, KINDS, partSaid, movedSince, periodSaid, spanSaid } from './analysis-words';
  import Chart from './Chart.svelte';
  import { balanceDrawn, flowDrawn, paceDrawn, plotHeight, type Size } from './chart-line';
  import Choices from './Choices.svelte';
  import Face from './Face.svelte';
  import AfterCards from './AfterCards.svelte';
  import Est from './Est.svelte';
  import {
    afterCardsSaid,
    approx,
    dayLong,
    dayShort,
    monthFull,
    monthName,
    names,
    owedSaid,
    plural,
    rupees,
    spoken,
  } from './format';
  import {
    comeBack,
    EVERY,
    focusPlace,
    openDay,
    PRESSED,
    RETURN,
    SELECTED,
    showList,
  } from './go';
  import LineChart from './LineChart.svelte';
  import { lookOf } from './looks';
  import Monthly from './Monthly.svelte';
  import Period from './Period.svelte';
  import Tile from './Tile.svelte';
  import { byFinger } from './touch';
  import type { MoneyCompared, MoneyPaid, MoneyPeriodKind, MoneyRow, MoneySpan } from './types';
  import Sort from './Sort.svelte';
  import { analysisInput, monthEnd, type View } from './view';

  let { host, view, wide }: { host: ScreenHost; view: View; wide: boolean } = $props();
  const app = useApp();
  const data = $derived(host.data<MoneyData>());
  const categories = $derived(data.overview?.categories ?? []);
  const analysis = $derived(data.analysis);
  /** What is held here answers another question than the one asked. */
  const stale = $derived(!analysis || data.analysisOf !== JSON.stringify(analysisInput(view)));
  // While another is read, the last stays; away from the Mac, it is not passed off as this.
  const shown = $derived(analysis && !(stale && host.off) ? analysis : null);
  const kind = $derived(view.period ?? 'this_month');
  const today = $derived(host.now.date);
  const touch = $derived(byFinger(app.device.platform));

  /* ---------- the period ---------- */
  /** The period a month was opened from, which Back returns to. */
  const BEFORE = 'money:before';
  const before = $derived(host.draft(BEFORE));
  $effect(() => {
    const was = before;
    if (!was) return;
    return untrack(() =>
      host.wayBack(() => {
        waiting = 0;
        host.setDraft(BEFORE, undefined);
        // Both keys, as one left out would keep what the month had.
        host.setView({ period: undefined, span: undefined, ...(JSON.parse(was) as View) });
      }),
    );
  });
  /**
   * Whether the days are the chosen kind's own. Those of a month opened, or stepped to, are not,
   * and no kind is marked then.
   */
  const own = $derived.by(() => {
    if (!view.span || kind === 'custom' || !shown) return true;
    const [year, month] = today.split('-').map(Number) as [number, number];
    const usual = { this_month: month, last_month: month - 1 }[kind as 'this_month' | 'last_month'];
    if (usual === undefined) return !shown.later;
    return shown.span.from.startsWith(new Date(Date.UTC(year, usual - 1)).toISOString().slice(0, 7));
  });
  const marked = $derived(own ? kind : '');
  function choose(period: MoneyPeriodKind) {
    host.setDraft(BEFORE, undefined);
    // Days of the user's own start as the ones shown.
    const span = period === 'custom' ? analysis?.span : undefined;
    waiting = 0;
    if (period !== 'custom' || span) host.setView({ period, span });
  }
  const offer = (anchor: HTMLElement) => {
    const props = {
      title: 'Period',
      options: KINDS,
      value: marked,
      choose: (value: string) => choose(value as MoneyPeriodKind),
    };
    host.panel({ kind: 'menu', label: 'Period', component: Choices, props }, anchor);
  };
  /*
   * The arrows go where the answer says. A press while another period is still read is kept,
   * forwards less back, and taken from that answer once it is there: none is lost, and none is
   * a step from an old one.
   */
  let waiting = $state(0);
  const stepTo = (span: MoneySpan) => host.setView({ period: kind, span });
  function press(by: 1 | -1) {
    const span = by > 0 ? shown?.later : shown?.earlier;
    if (stale) waiting += by;
    else if (span) stepTo(span);
  }
  $effect(() => {
    if (stale || !waiting || !shown) return;
    const by = Math.sign(waiting);
    const span = by > 0 ? shown.later : shown.earlier;
    untrack(() => {
      // Nothing further that way: the rest of the presses have nowhere to go.
      waiting = span ? waiting - by : 0;
      if (span) stepTo(span);
    });
  });
  /** Pressable while a period is read, as that one may go further than the one shown. */
  const arrow = (by: 1 | -1) =>
    shown && (stale || (by > 0 ? shown.later : shown.earlier)) ? () => press(by) : null;
  const days = $derived(kind === 'custom' ? (view.span ?? analysis?.span) : undefined);
  function between(from: string, to: string) {
    waiting = 0;
    host.setDraft(BEFORE, undefined);
    host.setView({ period: 'custom', span: { from, to } });
  }
  /** Back to the period that ends today, once another was gone to. */
  const back = $derived(
    view.span && kind !== 'custom'
      ? () => {
          waiting = 0;
          host.setDraft(BEFORE, undefined);
          host.setView({ span: undefined });
        }
      : null,
  );

  /* ---------- the figures ---------- */
  const total = $derived(shown?.total);
  /** What stands under what was spent: how the month goes, or how it changed. */
  const spentNote = $derived.by(() => {
    if (!shown) return '';
    if (shown.pace) return shown.pace.sentence;
    return shown.change ? changeSaid(shown.change.spent) : '';
  });
  /** A period that ends today is compared only as far as the banks are in. */
  const upTo = $derived(shown?.comparedTo ? `up to ${dayLong(shown.comparedTo, today)}` : '');
  /** Net balance on the last day of the period it is known for. */
  const net = $derived([...(shown?.net ?? [])].reverse().find((p) => p.amount !== null));
  /** A month still running ends ahead of today, which is then the day meant. */
  const netDay = $derived(net && net.day > today ? today : (net?.day ?? ''));
  /** How far the bank statements behind it go, and whether any bank is not known at all. */
  const netNote = $derived.by(() => {
    if (!net || !shown) return '';
    const at = shown.net.indexOf(net);
    // A bank long silent has no amount by then, and is no part of it.
    const banks = shown.accounts.filter((a) => a.kind === 'bank' && a.amounts[at] != null);
    const upTo = banks.flatMap((a) => a.asOf ?? []).sort()[0];
    const behind = upTo && net.estimated ? `, statements up to ${dayLong(upTo, today)}` : '';
    return `on ${dayLong(netDay, today)}${behind}${net.incomplete ? ', incomplete' : ''}`;
  });
  /** The whole of the figure's button, in words. */
  const netSaid = $derived.by(() => {
    if (!net) return '';
    const after = net.afterCards ? `. ${afterCardsSaid(net.afterCards)}` : '';
    return spoken(`Net balance, ${approx(rupees(net.amount!), net.estimated)} ${netNote}${after}`);
  });
  function accountsThen() {
    host.setDraft(PRESSED, 'net');
    openDay(host, netDay);
    focusPlace();
  }
  const nothing = $derived(
    !!shown &&
      shown.total.state === 'none' &&
      !shown.accounts.length &&
      !shown.balance.some((p) => p.amount !== null),
  );

  /* ---------- the chart ---------- */
  const SIDE = 'money:side';
  const SIDES = [
    { value: 'spending', label: 'Spending' },
    { value: 'flow', label: 'In and out' },
    { value: 'balance', label: 'Balance' },
  ];
  const side = $derived(host.draft(SIDE) ?? 'spending');
  const pace = $derived(shown?.pace);
  /** The line runs on past the day everything is known up to. */
  const unsure = $derived(
    !!pace && pace.spent.length > (pace.to?.startsWith(pace.month) ? Number(pace.to.slice(8)) : 0),
  );
  /** A month whose bank statements are not in says so: nothing in is not yet known to be nothing. */
  const waitingIn = $derived(!!pace && total?.state === 'partly' && !total.moneyIn);
  const spending = $derived.by(() => {
    const of = pace;
    return of ? (size: Size) => paceDrawn(of, today, size) : null;
  });
  /** The account the balance shown is of, which the one just chosen may not be yet. */
  const account = $derived.by(() => {
    const asked = (JSON.parse(data.analysisOf || '{}') as { account?: string }).account;
    return shown?.choices.find((c) => c.id === asked);
  });
  const owed = $derived(!!account && account.kind !== 'bank');
  const subject = $derived(account?.name ?? 'Net balance');
  const chosen = $derived.by(() => {
    const c = shown?.choices.find((c) => c.id === view.of);
    return c ? `${c.name}${c.kind === 'bank' ? '' : ', owed'}` : 'Net balance';
  });
  const sideSaid = $derived(
    side === 'balance' ? `${subject} over time` : side === 'flow' ? 'Money in and money out by month' : 'What was spent',
  );
  function accounts(anchor: HTMLElement) {
    const props = {
      title: 'Balance of',
      options: [
        { value: '', label: 'Net balance' },
        ...shown!.choices.map((c) => ({
          value: c.id,
          label: `${c.name}${c.kind === 'bank' ? '' : ', owed'}`,
        })),
      ],
      value: view.of ?? '',
      choose: (of: string) => host.setView({ of: of || undefined }),
    };
    host.panel({ kind: 'menu', label: 'Balance of', component: Choices, props }, anchor);
  }

  const months = $derived(
    (shown?.months ?? [])
      // A month still to come has nothing to lack.
      .filter((m) => m.month! <= today.slice(0, 7))
      .map((m) => ({ ...m, part: partSaid(m.month!, shown!.span) })),
  );
  const parts = $derived(months.filter((m) => m.state !== 'none' && (m.part || m.state === 'partly')));
  const gone = $derived(months.filter((m) => m.state === 'none'));
  const over = $derived(
    months.some((m) => m.state !== 'none' && m.left < 0 && !(m.state === 'partly' && !m.moneyIn)),
  );
  /** Over several months, a last one with no bank statements takes its spending from nothing. */
  const short = $derived.by(() => {
    const last = months.at(-1);
    return !shown?.pace && months.length > 1 && last?.state === 'partly' && !last.moneyIn ? last : null;
  });
  const known = $derived((shown?.balance ?? []).filter((p) => p.amount !== null));
  /** The balance at the end, and how far it moved. */
  const course = $derived.by(() => {
    const first = known[0];
    const last = known.at(-1);
    if (!first || !last) return null;
    const amount = { amount: last.amount!, owed, workedOut: last.estimated };
    const figure = owedSaid(amount);
    const change = last.amount! - first.amount!;
    const from = dayLong(first.day, today);
    const moved = known.length < 2 ? '' : `, ${movedSince(change, from, first.estimated || last.estimated)}`;
    // An end not all known says so, and with it that the difference is no sure one.
    // The same amount of Net balance is said to be of the same day as its figure.
    const on =
      !account && net && last.amount === net.amount
        ? ` ${netNote}`
        : ` on ${dayLong(last.day, today)}${last.incomplete ? ', incomplete' : ''}`;
    const since = first.incomplete && !last.incomplete && known.length > 1 ? ', incomplete' : '';
    return { figure, rest: `${on}${moved}${since}.` };
  });
  /** How high the last balance drawn stood, which an account with nothing known keeps. */
  let charted = $state(0);
  const flow = $derived.by(() => {
    const list = months;
    return (size: Size) => flowDrawn(list, size);
  });
  const balance = $derived.by(() => {
    const points = shown?.balance ?? [];
    // Beside Net balance, what each bank of it held on the day read.
    const banks = account
      ? []
      : (shown?.accounts ?? [])
          .filter((a) => a.kind === 'bank')
          .map((a) => ({
            name: a.name,
            at: new Map(
              shown!.net.flatMap((p, i) => {
                const amount = a.amounts[i];
                if (amount == null) return [];
                return [[p.day, { amount, estimated: !!a.estimated[i] }] as const];
              }),
            ),
          }));
    const of = { from: shown?.span.from ?? today, to: shown?.span.to ?? today, owed, today, banks };
    return (size: Size) => balanceDrawn(points, of, size);
  });

  /* ---------- categories and payees ---------- */
  /** The category opened in place, which stays while the user is elsewhere. */
  const OPENED = 'money:opened';
  const openedId = $derived(host.draft(OPENED));
  const toggle = (id: string) => host.setDraft(OPENED, openedId === id ? undefined : id);
  /** One with nothing now is not drawn. Not sorted stands last, whatever it comes to. */
  const drawnOf = (all: MoneyCompared[]) =>
    [...all]
      .filter((c) => c.amount !== 0 || c.payments > 0)
      .sort((a, b) => Number(a.category === 'unsorted') - Number(b.category === 'unsorted'));
  const counted = $derived(drawnOf(shown?.categories ?? []));
  const uncounted = $derived(drawnOf(shown?.uncounted ?? []));
  const largestOf = $derived(Math.max(1, ...[...counted, ...uncounted].map((c) => c.amount)));
  /** A bar's width. The smallest that is something still shows. */
  const share = (amount: number, of: number) =>
    `${amount <= 0 ? 0 : Math.max(2, Math.min(100, (amount / (of || 1)) * 100))}%`;
  const nameOf = (id: string) => lookOf(categories, id).name;
  const openName = $derived(
    [...counted, ...uncounted].some((c) => c.category === openedId) ? nameOf(openedId!) : '',
  );
  function categorySaid(c: MoneyCompared, isCounted: boolean) {
    const not = isCounted ? '' : ', not counted as spent';
    return `${nameOf(c.category)}, ${rupees(c.amount)}${not}, ${plural(c.payments, 'payment')}`;
  }
  /** What a category has that none of its subcategories shows. */
  const ownOf = (c: MoneyCompared) =>
    c.amount - c.subcategories.reduce((n, s) => n + s.amount, 0);

  /* ---------- opening, and coming back ---------- */
  function list(pressed: string, what: Partial<View>) {
    host.setDraft(PRESSED, pressed);
    const { from, to } = shown!.span;
    showList(host, { tfrom: from, tto: to, ...what });
  }
  const category = (id: string, pressed = `cat-${id}`) => list(pressed, { category: id });
  const payee = (p: MoneyPaid, pressed = `payee-${p.face.id}`) =>
    list(pressed, { payee: p.face.id!, payeeName: p.face.name });
  /** The list is at that payment, which is open. */
  function largest(row: MoneyRow) {
    host.setDraft(SELECTED, row.id);
    list(`row-${row.id}`, { at: row.date.slice(0, 7), tfrom: undefined, tto: undefined });
    if (host.phone) host.open(row.id);
  }
  /** By the button under the chart, Back returns to the reading and that button. */
  const READ = 'money:read';
  function leave(key: string, byButton: boolean) {
    host.setDraft(PRESSED, byButton ? 'chart-open' : 'chart');
    host.setDraft(READ, byButton ? key : undefined);
  }
  /** Read once, as the page comes back. */
  const returned = untrack(() =>
    host.draft(RETURN) !== undefined && host.draft(PRESSED) === 'chart-open'
      ? host.draft(READ)
      : undefined,
  );
  /** A month pressed is looked at by itself, here. */
  function month(month: string) {
    waiting = 0;
    // The first month opened: Back goes to where that started.
    if (!before) host.setDraft(BEFORE, JSON.stringify({ period: view.period, span: view.span }));
    host.setView(
      month === today.slice(0, 7)
        ? { period: 'this_month', span: undefined }
        : { period: 'last_month', span: { from: `${month}-01`, to: monthEnd(month) } },
    );
    // What was pressed goes with its chart.
    void tick().then(() =>
      root?.querySelector<HTMLElement>('.tx-period :is([role="radio"][tabindex="0"], .kind)')?.focus({ preventScroll: true }),
    );
  }
  function spentOn(day: string, byButton: boolean) {
    leave(day, byButton);
    showList(host, { tfrom: day, tto: day });
  }
  function balanceOn(day: string, byButton: boolean) {
    leave(day, byButton);
    openDay(host, day);
    focusPlace();
  }
  const sort = () => host.panel({ kind: 'modal', label: 'Sort payees', component: Sort });

  let root = $state<HTMLElement>();
  let heading = $state<HTMLElement>();
  // Opened at Every month, or come back to: once there is as much to scroll as there was.
  $effect(() => {
    if (!data.monthly || !(shown || host.off)) return;
    const every = host.draft(EVERY);
    if (!every) {
      if (host.draft(RETURN) !== undefined) void comeBack(host, root);
      return;
    }
    void tick().then(() => {
      host.setDraft(EVERY, undefined);
      heading?.scrollIntoView?.({ block: 'start' });
      heading?.focus({ preventScroll: true });
    });
  });
</script>

{#snippet paidLine(p: MoneyPaid)}
  <button type="button" class="tx-pline" aria-label="{p.face.name}, {rupees(p.amount)}, {plural(p.payments, 'payment')}. Show payments" data-at="in-{p.face.id}" onclick={() => payee(p, `in-${p.face.id}`)}>
    <Face face={p.face} {categories} category={p.category} size="s" />
    <span class="who"><b>{p.face.name}</b><small>{plural(p.payments, 'payment')}</small></span>
    <span class="tx-amt">{rupees(p.amount)}</span>
  </button>
{/snippet}

<!-- A subcategory's line, or the category's own, which opens its payments. -->
{#snippet subLine(id: string, name: string, amount: number, of: number)}
  <button type="button" class="tx-shd" aria-label="{name}, {rupees(amount)}. Show payments" data-at="cat-{id}" onclick={() => category(id)}>
    <b>{name}</b>
    <i class="tx-cbar" aria-hidden="true"><i style:width={share(amount, of)}></i></i>
    <span class="tx-amt">{rupees(amount)}</span>
    <Icon name="chevron" />
  </button>
{/snippet}

{#snippet crow(c: MoneyCompared, isCounted: boolean)}
  {@const look = lookOf(categories, c.category)}
  {@const open = openedId === c.category}
  <button type="button" class="tx-crow" class:tx-unfolded={open} style:--c={look.colour} aria-label={categorySaid(c, isCounted)} aria-expanded={open} data-at="open-{c.category}" onclick={() => toggle(c.category)}>
    <Tile {categories} id={c.category} />
    <b class="tx-cn">{look.name}</b>
    <i class="tx-cbar" aria-hidden="true"><i style:width={share(c.amount, largestOf)}></i></i>
    <span class="tx-ca">{rupees(c.amount)}</span>
    <Icon name={open ? 'down' : 'chevron'} />
  </button>
  {#if open}
    {@const subs = c.subcategories.filter((s) => s.amount !== 0 || s.payments > 0)}
    <div class="tx-opened" role="group" aria-label="In {look.name}" style:--c={look.colour}>
      {#each subs as s (s.category)}
        <section>
          {@render subLine(s.category, nameOf(s.category), s.amount, c.amount)}
          {#each s.payees as p (p.face.id)}{@render paidLine(p)}{/each}
        </section>
      {/each}
      {#if c.payees.length}
        <section>
          {#if subs.length}<p class="tx-shd tx-own"><b>No subcategory</b><i class="tx-cbar" aria-hidden="true"><i style:width={share(ownOf(c), c.amount)}></i></i><span class="tx-amt">{rupees(ownOf(c))}</span></p>{/if}
          {#each c.payees as p (p.face.id)}{@render paidLine(p)}{/each}
        </section>
      {/if}
      <button type="button" class="tx-all" data-at="cat-{c.category}" onclick={() => category(c.category)}>
        <span>All {look.name} payments</span><Icon name="chevron" />
      </button>
    </div>
  {/if}
{/snippet}

<div class="tx-analysis" bind:this={root}>
  <Period
    kinds={KINDS}
    kind={marked}
    onkind={(value) => choose(value as MoneyPeriodKind)}
    compact={host.phone}
    onchoose={offer}
    label={shown ? periodSaid(shown.kind, shown.span, today, host.phone) : ''}
    onearlier={arrow(-1)}
    onlater={arrow(1)}
    ontoday={back}
    from={days?.from}
    to={days?.to}
    {host}
    ondates={days ? between : undefined}
  />

  {#if !shown}
    <p class="quiet" role="status">{host.off ? 'That is not in the saved copy.' : 'Reading your analysis'}</p>
  {:else if nothing}
    <p class="quiet" role="status">No statements cover this period.</p>
  {:else}
    <div class="surface tx-sheet" aria-busy={stale}>
      <section class="tx-figures" aria-label="The whole period">
        <dl>
          <div class="spent">
            <dt>Spent</dt>
            <dd><b><span {@attach shrinkToFit}>{rupees(total!.spent)}</span></b>{#if spentNote}<small>{spentNote}</small>{/if}{#if upTo}<small>{upTo}</small>{/if}</dd>
          </div>
          <div>
            <dt>Money in</dt>
            <dd>{#if waitingIn}<b class="none">Not in yet</b>{:else}<b class="in"><span {@attach shrinkToFit}>{rupees(total!.moneyIn)}</span></b>{/if}{#if shown.change}<small>{changeSaid(shown.change.moneyIn)}</small>{/if}</dd>
          </div>
          <div>
            <dt>Left over</dt>
            <dd>{#if waitingIn}<b class="none">Not in yet</b>{:else}<b><span {@attach shrinkToFit}>{rupees(total!.left)}</span></b>{/if}{#if shown.change}<small>{changeSaid(shown.change.left)}</small>{/if}</dd>
          </div>
          <div>
            <dt>Net balance</dt>
            <dd>
              {#if net}
                <button type="button" class="open" data-at="net" aria-label="{netSaid}. Open Accounts" onclick={accountsThen}>
                  <b><span {@attach shrinkToFit}><Est said={approx(rupees(net.amount!), net.estimated)} /></span></b>
                  <small>{netNote}</small>
                  {#if net.afterCards}<small><AfterCards after={net.afterCards} /></small>{/if}
                </button>
              {:else}
                <small>Not known</small>
              {/if}
            </dd>
          </div>
        </dl>
        {#if short}<p class="sub cover">{monthName(short.month!)} has no bank statements yet, so Left over is too low.</p>{/if}
        {#if shown.compared}<p class="sub cover">Changes are against {spanSaid(shown.compared)}.</p>{/if}
        {#if shown.cover}<p class="sub cover">{shown.cover}</p>{/if}
      </section>

      <section class="tx-trend" aria-label={sideSaid}>
        <header>
          <Segmented
            label="What the chart shows"
            options={SIDES}
            value={side}
            onchange={(value) => host.setDraft(SIDE, value === 'spending' ? undefined : value)}
          />
          {#if side === 'balance'}
            <button type="button" class="tx-chip" aria-haspopup="dialog" aria-label="Balance of {chosen}. Change" onclick={(e) => accounts(e.currentTarget)}>
              <span>{chosen}</span><Icon name="down" />
            </button>
          {/if}
        </header>
        {#if side === 'balance'}
          {#if course}
            <div class="tx-course" bind:clientHeight={charted}>
              <p class="said"><b><Est said={course.figure} /></b><Est said={course.rest} /></p>
              <p class="tx-keyline">
                <span><i class="line" class:owed aria-hidden="true"></i>{subject}</span>
                {#if known.some((p) => p.incomplete)}<span><i class="line dash" aria-hidden="true"></i>Incomplete</span>{/if}
              </p>
              <LineChart label="{subject} over time" about={data.analysisOf} make={balance} phone={host.phone} {touch} noun="a day" open={balanceOn} again={returned} />
            </div>
          {:else}
            <!-- As high as a chart, so that choosing an account does not move what is under it. -->
            <div class="tx-noplot" style:min-height="{charted || plotHeight({ zoom: app.zoom, phone: host.phone }) + (touch ? 150 : 90)}px">
              <p class="said">Nothing is known in this period.</p>
            </div>
          {/if}
        {:else if side === 'flow'}
          <p class="tx-keyline">
            <span><i class="line" aria-hidden="true"></i>Money in</span>
            <span><i class="line out" aria-hidden="true"></i>Money out</span>
            <span><i class="area" aria-hidden="true"></i>Left over</span>
            {#if over}<span><i class="area over" aria-hidden="true"></i>More out than in</span>{/if}
            {#if parts.length}<span><i class="line dash" aria-hidden="true"></i>Part of a month</span>{/if}
          </p>
          <LineChart label="Money in and money out by month" about={data.analysisOf} make={flow} phone={host.phone} {touch} noun="a month" open={month} />
          {#if parts.length}<p class="sub">Part of a month: {names(parts.map((m) => m.part ?? monthFull(m.month!)))}.</p>{/if}
        {:else if spending}
          <p class="tx-keyline">
            <span><i class="line" aria-hidden="true"></i>Spent so far</span>
            {#if pace!.usual.length}<span><i class="line dash" aria-hidden="true"></i>A usual month</span>{/if}
            {#if unsure}<span><i class="line part" aria-hidden="true"></i>Not all statements are in</span>{/if}
          </p>
          <LineChart label="Spent by each day" about={data.analysisOf} make={spending} phone={host.phone} {touch} noun="a day" open={spentOn} again={returned} />
        {:else}
          <Chart {months} {categories} {today} open={month} show={(id) => category(id, `key-${id}`)} />
        {/if}
        {#if gone.length}<p class="sub">No statements: {names(gone.map((m) => monthFull(m.month!)))}.</p>{/if}
      </section>

      <div class="tx-pair">
        <section class="tx-cats-over" aria-label="Categories">
          <header>
            <h2>Categories</h2>
            {#if counted.length || uncounted.length}<span class="sub">{openName ? `Press ${openName} again to close it` : 'Press one to see what is in it'}</span>{/if}
          </header>
          <div class="rows">
            {#each counted as c (c.category)}{@render crow(c, true)}{/each}
          </div>
          {#if counted.length}
            <div class="total"><span>Spent</span><b>{rupees(shown.total.spent)}</b></div>
          {:else}
            <p class="sub">Nothing was spent.</p>
          {/if}
          {#if uncounted.length}
            <h3>Not counted as spent</h3>
            <div class="rows">
              {#each uncounted as c (c.category)}{@render crow(c, false)}{/each}
            </div>
          {/if}
        </section>
        <section class="tx-paid" aria-label="Paid the most">
          <header><h2>Paid the most</h2></header>
          {#each shown.payees as p (p.face.id)}
            <button type="button" class="tx-prow" aria-label="{p.face.name}, {rupees(p.amount)}, {plural(p.payments, 'payment')}. Show payments" data-at="payee-{p.face.id}" onclick={() => payee(p)}>
              <Face face={p.face} {categories} category={p.category} size="s" />
              <span class="who"><b>{p.face.name}</b><small>{plural(p.payments, 'payment')}</small></span>
              <span class="tx-amt">{rupees(p.amount)}</span>
            </button>
          {:else}
            <p class="sub">Nothing was spent.</p>
          {/each}
        </section>
      </div>
    </div>
    {#if shown.largest.length}
      <section class="surface tx-largest" aria-label="Largest payments">
        <h2>Largest payments</h2>
        {#each shown.largest as row (row.id)}
          <button type="button" class="tx-prow" data-at="row-{row.id}" onclick={() => largest(row)}>
            <Face face={row.face} {categories} category={row.category} size="s" />
            <span class="who"><b>{row.face.name}</b><small>{dayShort(row.date)} · {lookOf(categories, row.category).name}</small></span>
            <span class="tx-amt">{rupees(row.amount)}</span>
          </button>
        {/each}
      </section>
    {/if}
  {/if}

  <section class="tx-every" aria-labelledby="tx-every">
    <header>
      <h2 id="tx-every" tabindex="-1" bind:this={heading}>Every month</h2>
      <span class="sub">What goes out each month, and whether it has come</span>
    </header>
    <Monthly {host} {wide} />
  </section>

  {#if data.overview?.who.count}
    {@const strip = data.overview.who}
    <button type="button" class="tx-strip tx-sortline surface" aria-haspopup="dialog" onclick={sort}>
      <span class="grow"><b>Sort {plural(strip.count, 'payee')}</b><small>{strip.guessed ? `${rupees(strip.total)} to look at, ${strip.guessed} guessed by AI` : `${rupees(strip.total)} not sorted`}{data.overview.guessing.asking ? ' · AI is guessing' : ''}</small></span>
      <Icon name="chevron" />
    </button>
  {/if}
</div>
