<!-- One account or group: its balance, what goes in and out of it, and its transactions. -->
<script lang="ts">
  import { untrack } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import { shrinkToFit } from '../../lib/design/fit';
  import { byFinger } from './touch';
  import type { ScreenHost } from '../../lib/modules/types';
  import { useApp } from '../../shell/store.svelte';
  import AccountBills from './AccountBills.svelte';
  import AccountLows from './AccountLows.svelte';
  import AccountRepeats from './AccountRepeats.svelte';
  import AccountSpending from './AccountSpending.svelte';
  import { ending, figure, gaps, holds, KIND_ICON, KIND_WORD, sharing, since } from './accounts-words';
  import type { MoneyData } from './adapter';
  import { movedSince } from './analysis-words';
  import { balanceDrawn } from './chart-line';
  import Choices from './Choices.svelte';
  import { spanSaid } from './dates';
  import Est from './Est.svelte';
  import { approx, dayLong, monthFull, rupees } from './format';
  import { closePage, comeBack, NARROWED_FROM, openDay, pressed, RETURN, stepBack } from './go';
  import LineChart from './LineChart.svelte';
  import List from './List.svelte';
  import MonthBars from './MonthBars.svelte';
  import Period from './Period.svelte';
  import Rename from './Rename.svelte';
  import type { MoneyPeriodKind, MoneySpan } from './types';
  import { accountInput, EVERYTHING, PLACES, type View } from './view';

  let { host, view, wide }: { host: ScreenHost; view: View; wide: boolean } = $props();
  const app = useApp();
  const data = $derived(host.data<MoneyData>());
  const categories = $derived(data.overview?.categories ?? []);
  const asked = $derived(JSON.stringify(accountInput(view)));
  /** What is held here answers another question than the one asked. */
  const stale = $derived(data.accountOf !== asked);
  const of = $derived((JSON.parse(data.accountOf || '{}') as { id?: string }).id);
  // While another period is read, the last stays, but never another account's.
  const page = $derived(data.account && of === view.open && !(stale && host.off) ? data.account : null);
  const holding = $derived(page?.holding);
  const today = $derived(page?.today ?? host.now.date);
  const touch = $derived(byFinger(app.device.platform));

  const backTo = $derived(PLACES.find((p) => p.value === (view.via ?? 'accounts'))!.label);
  // Its statements may be removed while it is open.
  $effect(() => {
    if (stale || data.account || !data.overview) return;
    untrack(() => {
      host.notify('That account is not here any more.');
      closePage(host);
    });
  });

  /* ---------- the head ---------- */
  const group = $derived(!!holding?.group);
  const members = $derived(holding ? [...holding.accounts, ...holding.older] : []);
  const about = $derived.by(() => {
    if (!holding) return '';
    const what = group ? holds(holding) : [KIND_WORD[holding.kind], members[0] ? ending(members[0]) : ''].filter(Boolean).join(' ');
    const from = members.flatMap((m) => (m.from ? [m.from] : [])).sort()[0];
    const to = members.flatMap((m) => (m.to ? [m.to] : [])).sort().at(-1);
    if (!from || !to) return what;
    const missing = gaps(holding);
    // Always with its year: the statements may stop long ago.
    const covered = `Statements from ${monthFull(from.slice(0, 7))} to ${dayLong(to, '')}`;
    return `${what}. ${covered}${missing.length ? '' : ', nothing missing'}`;
  });
  const under = $derived.by(() => {
    if (!page || !holding?.balance) return '';
    const old = since(holding, today);
    if (page.sharedWith.length) return [sharing(page.sharedWith), old].filter(Boolean).join('. ');
    // A card in credit owes nothing, which its figure says.
    const owes = holding.balance.owed && holding.balance.amount >= 0;
    const when = old || (owes ? 'owed today' : 'today');
    const bills = group && holding.kind === 'card' && holding.lines.length > 1 ? `, on ${holding.lines.length} bills` : '';
    return `${when}${holding.balance.owed ? bills : ''}`;
  });

  /* ---------- the period ---------- */
  const KINDS: { value: MoneyPeriodKind; label: string }[] = [
    { value: 'three', label: '3 months' },
    { value: 'six', label: '6 months' },
    { value: 'twelve', label: 'Last year' },
    { value: 'all', label: 'All' },
    { value: 'custom', label: 'Custom' },
  ];
  const kind = $derived(view.aperiod ?? 'twelve');
  function choose(aperiod: MoneyPeriodKind) {
    // Days of the user's own start as the ones shown.
    const aspan = aperiod === 'custom' ? page?.span : undefined;
    if (aperiod !== 'custom' || aspan) host.setView({ aperiod, aspan });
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
  const step = (aspan: MoneySpan | null | undefined) =>
    aspan ? () => host.setView({ aperiod: kind, aspan }) : null;
  const days = $derived(kind === 'custom' ? (view.aspan ?? page?.span) : undefined);
  const between = (from: string, to: string) =>
    host.setView({ aperiod: 'custom', aspan: { from, to } });
  const said = $derived(page ? spanSaid(page.span.from, page.span.to) : '');
  const period = $derived(
    kind === 'custom' ? said : KINDS.find((k) => k.value === kind)!.label,
  );

  /* ---------- the balance line ---------- */
  const owed = $derived(holding?.kind !== 'bank');
  const known = $derived((page?.course ?? []).filter((p) => p.amount !== null));
  const note = $derived.by(() => {
    const first = known[0];
    const last = known.at(-1);
    if (!first || !last || known.length < 2) return '';
    if (owed) {
      const top = known.reduce((a, b) => (b.amount! > a.amount! ? b : a));
      return `Highest ${approx(rupees(top.amount!), top.estimated)} on ${dayLong(top.day, today)}`;
    }
    const moved = movedSince(
      last.amount! - first.amount!,
      dayLong(first.day, today),
      first.estimated || last.estimated,
    );
    return moved.charAt(0).toUpperCase() + moved.slice(1);
  });
  const chart = $derived.by(() => {
    const course = page?.course ?? [];
    const dates = page?.span ?? { from: today, to: today };
    const span = { ...dates, owed, today, zero: true, tall: 240 };
    return (size: Parameters<typeof balanceDrawn>[2]) => balanceDrawn(course, span, size);
  });
  const title = $derived(owed ? 'What was owed' : 'Balance');

  /* ---------- narrowing the list below ---------- */
  let listing = $state<HTMLElement>();
  function narrow(what: Partial<View>) {
    host.setView({ ...EVERYTHING, ...what });
    // The page alone: `scrollIntoView` would move the whole window under it too.
    const page = document.getElementById('scroll');
    if (page) host.setDraft(NARROWED_FROM, String(page.scrollTop));
    if (page && listing)
      page.scrollTop += listing.getBoundingClientRect().top - page.getBoundingClientRect().top - 12;
  }
  // After Back has shown all of the list again: up to what was pressed.
  let root = $state<HTMLElement>();
  $effect(() => {
    const narrowed = view.at || view.category || view.payee;
    if (!narrowed && host.draft(RETURN) !== undefined && page) untrack(() => void comeBack(host, root));
  });
  /** What was pressed of the period's sums lists that period, so that the two agree. */
  const within = () => ({ tfrom: page!.span.from, tto: page!.span.to });
  const category = (id: string) => narrow({ category: id, ...within() });
  const payee = (id: string, name: string) => narrow({ payee: id, payeeName: name, ...within() });
  const month = (at: string) => narrow({ at });
  const moved = $derived(
    !!page?.months.some((m) =>
      owed ? m.ownIn || m.moneyOut : m.moneyIn || m.moneyOut,
    ),
  );
</script>

<div class="tx-account-page" bind:this={root} onclickcapture={pressed(host)}>
  <button type="button" class="tx-crumb" onclick={() => stepBack(host)}><Icon name="back" />{backTo}</button>
  {#if !page || !holding}
    <p class="quiet" role="status">{host.off ? 'That is not in the saved copy.' : 'Reading this account'}</p>
  {:else}
    <header class="tx-ahead">
      <span class="tx-btile" class:stone={holding.kind !== 'bank'} aria-hidden="true"><Icon name={KIND_ICON[holding.kind]} /></span>
      <div class="named">
        <Rename id={holding.id} name={holding.name} action={group ? 'rename_group' : 'rename_account'} field="Name" button="Rename {group ? 'group' : 'account'}" empty="its own name" emptyKeeps={!group} max={40} heading="h2" hint="The new name shows everywhere, past payments included." {host} />
        <p class="sub about">{about}</p>
        {#each gaps(holding) as gap (gap)}<p class="sub tx-missing"><Icon name="warn" />{gap}</p>{/each}
      </div>
      <div class="held">
        <b><span {@attach shrinkToFit}><Est said={holding.balance ? figure(holding.balance) : 'Not known'} /></span></b>
        {#if under}<span class="sub">{under}</span>{/if}
      </div>
    </header>

    <Period kinds={KINDS} {kind} onkind={(k) => choose(k as MoneyPeriodKind)} compact={host.phone} onchoose={offer} label={said} onearlier={step(page.earlier)} onlater={step(page.later)} from={days?.from} to={days?.to} max={today} ondates={days ? between : undefined} host={days ? host : undefined} />

    {#if known.length}
      <section class="surface tx-box" aria-label={title} aria-busy={stale || undefined}>
        <header>
          <h3>{title}</h3>
          {#if note}<span><Est said={note} /></span>{/if}
        </header>
        <LineChart label="{holding.name}, {title.toLowerCase()}" about={data.accountOf} make={chart} phone={host.phone} {touch} noun="a day" open={(day) => openDay(host, day)} />
      </section>
    {/if}

    <div class="tx-two">
      <div>
        {#if moved}<MonthBars months={page.months} kind={holding.kind} average={page.average} pick={month} />{/if}
        {#if page.repeats.length}<AccountRepeats repeats={page.repeats} {today} {payee} />{/if}
      </div>
      <div>
        {#if page.categories.length || page.payees.length}
          <AccountSpending {categories} spent={page.categories} payees={page.payees} {period} {category} {payee} />
        {/if}
        {#if page.lowest.length}<AccountLows lowest={page.lowest} {today} pick={month} />{/if}
        {#if page.bills.length}<AccountBills bills={page.bills} {today} pick={month} />{/if}
      </div>
    </div>
  {/if}
  <h3 class="tx-acall" bind:this={listing}>All transactions of this {group ? 'group' : 'account'}</h3>
  <List {host} {view} {wide} />
</div>
