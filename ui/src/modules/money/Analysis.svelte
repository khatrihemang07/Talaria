<!--
  What is changing over time: a period, its four figures, one chart, the categories and who was
  paid the most. Its last part is what goes out every month.
-->
<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { shrinkToFit } from '../../lib/design/fit';
  import Icon from '../../lib/design/Icon.svelte';
  import Segmented from '../../lib/design/Segmented.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import { useApp } from '../../shell/store.svelte';
  import AccountCourses from './AccountCourses.svelte';
  import { movedSaid } from './account-courses';
  import type { MoneyData } from './adapter';
  import {
    categoryChange,
    changeSaid,
    KINDS,
    partSaid,
    periodSaid,
    spanSaid,
    splitSaid,
  } from './analysis-words';
  import {
    balanceDrawn,
    dayNumber,
    flowDrawn,
    plotHeight,
    runs,
    type Size,
    sparkSpots,
  } from './chart-line';
  import Choices from './Choices.svelte';
  import Face from './Face.svelte';
  import { owedSaid, dayLong, monthFull, monthName, names, plural, rupees } from './format';
  import { comeBack, EVERY, focusPlace, goTo, PRESSED, RETURN, showList } from './go';
  import LineChart from './LineChart.svelte';
  import { lookOf } from './looks';
  import Monthly from './Monthly.svelte';
  import Period from './Period.svelte';
  import Tile from './Tile.svelte';
  import type { MoneyCompared, MoneyPaid, MoneyPeriodKind, MoneySpan } from './types';
  import { analysisInput, LONGEST, type View } from './view';

  let { host, view, wide }: { host: ScreenHost; view: View; wide: boolean } = $props();
  const app = useApp();
  const data = $derived(host.data<MoneyData>());
  const categories = $derived(data.overview?.categories ?? []);
  const analysis = $derived(data.analysis);
  /** What is held here answers another question than the one asked. */
  const stale = $derived(!analysis || data.analysisOf !== JSON.stringify(analysisInput(view)));
  // While another is read, the last stays; away from the Mac, it is not passed off as this.
  const shown = $derived(analysis && !(stale && host.off) ? analysis : null);
  const kind = $derived(view.period ?? 'six');
  const today = $derived(host.now.date);
  /** A finger has no hover, so what opens is a button: by the pointer, never by the width. */
  const touch = $derived(
    app.device.platform === 'android' || !!window.matchMedia?.('(pointer: coarse)').matches,
  );

  /* ---------- the period ---------- */
  function choose(period: MoneyPeriodKind) {
    // Days of the user's own start as the ones shown.
    const span = period === 'custom' ? analysis?.span : undefined;
    waiting = 0;
    if (period !== 'custom' || span) host.setView({ period, span });
  }
  const offer = (anchor: HTMLElement) => {
    const props = {
      title: 'Period',
      options: KINDS,
      value: kind,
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
    host.setView({ period: 'custom', span: { from, to } });
  }
  function wrongDays(from: string, to: string) {
    if (!from || !to) return 'Choose a From and a To date.';
    if (from > to) return 'From is after To.';
    return dayNumber(to) - dayNumber(from) > LONGEST ? 'Choose ten years or less.' : '';
  }

  /* ---------- the figures ---------- */
  const total = $derived(shown?.total);
  const figures = $derived(
    total
      ? (
          [
            ['Money in', 'moneyIn'],
            ['Spent', 'spent'],
            ['Loans', 'beside'],
            ['Left over', 'left'],
          ] as const
        ).map(([name, key]) => ({
          name,
          value: total[key],
          change: shown!.before ? changeSaid(total[key] - shown!.before[key]) : null,
        }))
      : [],
  );
  const nothing = $derived(
    !!shown &&
      shown.total.state === 'none' &&
      !shown.accounts.length &&
      !shown.balance.some((p) => p.amount !== null),
  );

  /* ---------- the chart ---------- */
  const SIDE = 'money:side';
  const side = $derived(host.draft(SIDE) === 'balance' ? 'balance' : 'flow');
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

  /** A row of "Balance of each account", pressed: the chart draws it. */
  function draw(of: string) {
    host.setDraft(SIDE, 'balance');
    host.setView({ of: of || undefined });
    // Out of view, as on a phone, the chart would change unseen.
    void tick().then(() => {
      if (trend && trend.getBoundingClientRect().top < 0) trend.scrollIntoView?.({ block: 'start' });
    });
  }
  let trend = $state<HTMLElement>();
  const drawnOf = $derived(
    side === 'balance' ? (shown?.choices.find((c) => c.id === view.of)?.id ?? '') : null,
  );

  const months = $derived(
    (shown?.months ?? []).map((m) => ({ ...m, part: partSaid(m.month!, shown!.span) })),
  );
  const parts = $derived(months.filter((m) => m.state !== 'none' && (m.part || m.state === 'partly')));
  const gone = $derived(months.filter((m) => m.state === 'none'));
  const over = $derived(months.some((m) => m.state !== 'none' && m.left < 0));
  const known = $derived((shown?.balance ?? []).filter((p) => p.amount !== null));
  /** The balance at the end, and how far it moved. */
  const course = $derived.by(() => {
    const first = known[0];
    const last = known.at(-1);
    if (!first || !last) return null;
    const amount = { amount: last.amount!, owed };
    const figure = owedSaid(amount);
    const change = last.amount! - first.amount!;
    const from = dayLong(first.day, today);
    const than = Math.abs(change) < 100_00 ? 'as' : 'than';
    const moved = known.length < 2 ? '' : `, ${movedSaid(change)} ${than} on ${from}`;
    // An end not all known says so, and with it that the difference is no sure one.
    const on = ` on ${dayLong(last.day, today)}${last.incomplete ? ', incomplete' : ''}`;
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
              shown!.net.flatMap((p, i): [string, number][] => {
                const amount = a.amounts[i];
                return amount == null ? [] : [[p.day, amount]];
              }),
            ),
          }));
    const of = { from: shown?.span.from ?? today, to: shown?.span.to ?? today, owed, today, banks };
    return (size: Size) => balanceDrawn(points, of, size);
  });

  /* ---------- categories and payees ---------- */
  /** The months there is anything to draw of. */
  const drawn = $derived(months.flatMap((m, i) => (m.state === 'none' ? [] : [i])));
  const valuesOf = (c: MoneyCompared) => drawn.map((i) => c.months[i] ?? 0);
  const spark = (c: MoneyCompared) => {
    const part = drawn.map((i) => !!months[i]!.part || months[i]!.state === 'partly');
    return sparkSpots(valuesOf(c), part, 96, 28);
  };
  function categorySaid(c: MoneyCompared) {
    const values = valuesOf(c);
    // Ten years of months are too many to say in a name.
    const each =
      drawn.length <= 12
        ? ` ${drawn.map((i, n) => `${monthName(months[i]!.month!)} ${rupees(values[n]!)}`).join(', ')}.`
        : '';
    const change = c.change === null ? '' : `, ${categoryChange(c.change)}`;
    return `${lookOf(categories, c.category).name}, ${rupees(c.amount)}${change}, ${plural(c.payments, 'payment')}.${each} Show payments`;
  }

  /* ---------- opening, and coming back ---------- */
  function list(pressed: string, what: Partial<View>) {
    host.setDraft(PRESSED, pressed);
    const { from, to } = shown!.span;
    showList(host, { ...what, tmonth: '', tfrom: from, tto: to });
  }
  const category = (c: MoneyCompared) => list(`cat-${c.category}`, { category: c.category });
  const payee = (p: MoneyPaid) =>
    list(`payee-${p.face.id}`, { payee: p.face.id!, payeeName: p.face.name });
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
  function month(month: string, byButton: boolean) {
    leave(month, byButton);
    goTo(host, 'overview', { month, day: undefined });
    focusPlace();
  }
  function day(day: string, byButton: boolean) {
    leave(day, byButton);
    goTo(host, 'balances', { day });
    focusPlace();
  }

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

<div class="tx-analysis" bind:this={root}>
  <Period
    kinds={KINDS}
    {kind}
    onkind={(value) => choose(value as MoneyPeriodKind)}
    compact={host.phone}
    onchoose={offer}
    label={shown ? periodSaid(shown.kind, shown.span, host.phone) : ''}
    onearlier={arrow(-1)}
    onlater={arrow(1)}
    from={days?.from}
    to={days?.to}
    max={today}
    ondates={days ? between : undefined}
    check={wrongDays}
  />

  {#if !shown}
    <p class="quiet" role="status">{host.off ? 'That is not in the saved copy.' : 'Reading your analysis'}</p>
  {:else if nothing}
    <p class="quiet" role="status">No statements cover this period.</p>
  {:else}
    <div class="surface tx-sheet" aria-busy={stale}>
      <section class="tx-figures" aria-label="The whole period">
        <dl>
          {#each figures as f (f.name)}
            <div>
              <dt>{f.name}</dt>
              <dd><b><span {@attach shrinkToFit}>{rupees(f.value)}</span></b>{#if f.change}<small>{f.change}</small>{/if}</dd>
            </div>
          {/each}
        </dl>
        <p class="split-said">{splitSaid(shown.total)}</p>
        <p class="sub">{shown.compared ? `Before is ${spanSaid(shown.compared)}.` : 'No comparison: statements do not cover as long just before, in whole months.'}</p>
      </section>

      <section class="tx-trend" bind:this={trend} aria-label={side === 'balance' ? `${subject} over time` : 'Money in and money out by month'}>
        <header>
          <Segmented
            label="What the chart shows"
            options={[
              { value: 'flow', label: 'In and out' },
              { value: 'balance', label: 'Balance' },
            ]}
            value={side}
            onchange={(value) => host.setDraft(SIDE, value === 'balance' ? value : undefined)}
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
            <p class="said"><b>{course.figure}</b>{course.rest}</p>
            <p class="tx-keyline">
              <span><i class="line" class:owed aria-hidden="true"></i>{subject}</span>
              {#if known.some((p) => p.incomplete)}<span><i class="line dash" aria-hidden="true"></i>Incomplete</span>{/if}
            </p>
            <LineChart label="{subject} over time" about={data.analysisOf} make={balance} phone={host.phone} {touch} noun="a day" open={day} again={returned} />
            </div>
          {:else}
            <!-- As high as a chart, so that choosing an account does not move what is under it. -->
            <div class="tx-noplot" style:min-height="{charted || plotHeight({ zoom: app.zoom, phone: host.phone }) + (touch ? 150 : 90)}px">
              <p class="said">Nothing is known in this period.</p>
            </div>
          {/if}
        {:else}
          <p class="tx-keyline">
            <span><i class="line" aria-hidden="true"></i>Money in</span>
            <span><i class="line out" aria-hidden="true"></i>Money out: spent and loans</span>
            <span><i class="area" aria-hidden="true"></i>Left over</span>
            {#if over}<span><i class="area over" aria-hidden="true"></i>More out than in</span>{/if}
            {#if parts.length}<span><i class="line dash" aria-hidden="true"></i>Part of a month</span>{/if}
          </p>
          <LineChart label="Money in and money out by month" about={data.analysisOf} make={flow} phone={host.phone} {touch} noun="a month" open={month} again={returned} />
          {#if parts.length}<p class="sub">Part of a month: {names(parts.map((m) => m.part ?? monthFull(m.month!)))}.</p>{/if}
        {/if}
        {#if gone.length}<p class="sub">No statements: {names(gone.map((m) => monthFull(m.month!)))}.</p>{/if}
      </section>

      <AccountCourses analysis={shown} {today} shown={drawnOf} {draw} />

      <div class="tx-pair">
        <section class="tx-cats-over" class:alone={!shown.compared} aria-label="Categories">
          <header>
            <h2>Categories</h2>
            {#if shown.compared}<span class="sub">Change from before</span>{/if}
          </header>
          <div class="rows">
            {#each shown.categories as c (c.category)}
              {@const look = lookOf(categories, c.category)}
              {@const spots = spark(c)}
              <button type="button" class="tx-crow" style:--c={look.colour} aria-label={categorySaid(c)} data-at="cat-{c.category}" onclick={() => category(c)}>
                <Tile {categories} id={c.category} />
                <b class="cn">{look.name}</b>
                <svg class="spark" viewBox="0 0 96 28" preserveAspectRatio="none" aria-hidden="true">
                  {#each runs(spots) as r, i (i)}<path class:dash={r.dash} d={r.d} />{/each}
                  <!-- A line of no length with a round end, which stays a circle however the box is drawn. -->
                  {#if spots.length}<path class="end" d="M{spots.at(-1)!.x} {spots.at(-1)!.y}h0" />{/if}
                </svg>
                <span class="ca">{rupees(c.amount)}</span>
                {#if c.change !== null}<span class="cd">{categoryChange(c.change)}</span>{/if}
              </button>
            {/each}
          </div>
          {#if shown.categories.length}
            <div class="total"><span>Spent</span><b>{rupees(shown.total.spent)}</b></div>
          {:else}
            <p class="sub">Nothing was spent.</p>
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
  {/if}

  <section class="tx-every" aria-labelledby="tx-every">
    <header>
      <h2 id="tx-every" tabindex="-1" bind:this={heading}>Every month</h2>
      <span class="sub">The last twelve months, whatever period is chosen above</span>
    </header>
    <Monthly {host} {wide} />
  </section>
</div>
