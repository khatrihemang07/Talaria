<!-- What was held and owed on one day, and every account, each with a page of its own. -->
<script lang="ts">
  import { shrinkToFit } from '../../lib/design/fit';
  import Icon from '../../lib/design/Icon.svelte';
  import { byFinger } from './touch';
  import type { ScreenHost } from '../../lib/modules/types';
  import { useApp } from '../../shell/store.svelte';
  import AccountMembers from './AccountMembers.svelte';
  import AfterCards from './AfterCards.svelte';
  import AccountRow from './AccountRow.svelte';
  import { figure } from './accounts-words';
  import type { MoneyData } from './adapter';
  import { balanceDrawn } from './chart-line';
  import Est from './Est.svelte';
  import { approx, dayLong, names, rupees } from './format';
  import { comeBack, openAccount, pressed, RETURN } from './go';
  import LineChart from './LineChart.svelte';
  import { putBack, setDay } from './put-back';
  import type { MoneyHolding } from './types';
  import { dayRefused, type View } from './view';

  let { host, view }: { host: ScreenHost; view: View } = $props();
  const app = useApp();
  const data = $derived(host.data<MoneyData>());
  const balances = $derived(data.balances);
  const wanted = $derived(view.day ?? '');
  /** What is held here is of another day than the one asked for. */
  const stale = $derived(!balances || data.balancesOf !== wanted);
  const today = $derived(balances?.today ?? host.now.date);
  // While another day is read, the last stays; away from the Mac, it is not passed off as this.
  const shown = $derived(balances && !(stale && host.off) ? balances : null);
  const day = $derived(!stale ? balances!.day : wanted && wanted < today ? wanted : today);
  const touch = $derived(byFinger(app.device.platform));

  const FIRST = '2000-01-01';
  /** Why the day typed was not taken. */
  let wrong = $state('');
  const goDay = (to: string) => {
    wrong = '';
    host.setView({ day: to === today ? undefined : to });
  };
  const later = $derived(
    balances?.later && balances.later > today ? today : (balances?.later ?? null),
  );
  const after = $derived(later && later !== day ? later : null);
  const before = $derived(balances?.earlier ?? null);
  /*
   * A date field says a day has changed at every valid one passed on the way to the one typed. So
   * what is typed waits for Enter or for leaving the field; a day picked is taken at once.
   */
  let typing = false;
  function key(e: KeyboardEvent & { currentTarget: HTMLInputElement }) {
    if (e.key === 'Enter') commit(e.currentTarget);
    else if (e.key !== 'Tab' && e.key !== 'Shift' && e.key !== 'Escape') {
      typing = true;
      wrong = '';
    }
  }
  function commit(field: HTMLInputElement) {
    typing = false;
    const { value } = field;
    // A field left empty, or as it was, asks for nothing.
    const bad = field.validity.badInput;
    if (!bad && (!value || value === day)) {
      field.value = day;
      return;
    }
    const why = bad
      ? 'That is not a whole, real date.'
      : dayRefused(value) || (value > today ? 'Balances go up to today.' : '');
    if (!why) return goDay(value);
    wrong = why;
    setDay(field, day);
  }
  function undo(field: HTMLInputElement) {
    typing = false;
    wrong = '';
    setDay(field, day);
  }

  const label = $derived(
    shown && shown.net !== null && shown.unknown.length ? 'Net balance, incomplete' : 'Net balance',
  );
  const sentence = $derived.by(() => {
    if (!shown) return '';
    if (shown.net !== null) {
      const old = shown.bank.flatMap((h) => (h.asOf ? [h.asOf] : [])).sort()[0];
      const from =
        old && shown.estimated
          ? ` Statements go up to ${dayLong(old, today)}, and the rest is estimated.`
          : '';
      return `Held in your bank accounts. Cards and loans are not in it.${from}`;
    }
    const silent = shown.old.some((h) => h.kind === 'bank');
    return silent && !shown.unknown.length
      ? 'No bank account has a recent enough statement.'
      : 'No bank balance is known for this day.';
  });
  const noCardAmount = $derived(
    shown?.unknownCards.length
      ? `No amount is known for ${names(shown.unknownCards)} on this day.`
      : '',
  );
  const stopped = $derived(
    shown?.old.flatMap((h) => [...h.accounts, ...h.older]).length === 1
      ? 'Its statements stopped more than 60 days before this day. It is not in net.'
      : 'Their statements stopped more than 60 days before this day. They are not in net.',
  );
  /** What a group of cards or loans owes together, estimated where any of it is. */
  const owed = (amount: number, all: MoneyHolding[]) =>
    figure({ amount, owed: true, workedOut: all.some((h) => h.balance?.workedOut) });
  const loans = (all: MoneyHolding[]) => all.reduce((n, h) => n + (h.balance?.amount ?? 0), 0);

  const points = $derived(shown?.course.filter((p) => p.amount !== null) ?? []);
  const chart = $derived.by(() => {
    const course = shown?.course ?? [];
    const of = { from: course[0]?.day ?? day, to: day, owed: false, today, zero: true, tall: 200 };
    return (size: Parameters<typeof balanceDrawn>[2]) => balanceDrawn(course, of, size);
  });

  /* ---------- which groups are unfolded, and their older accounts ---------- */
  const folds = $derived(view.folds ?? []);
  const toggle = (id: string) =>
    host.setView({ folds: folds.includes(id) ? folds.filter((f) => f !== id) : [...folds, id] });

  let root = $state<HTMLElement>();
  $effect(() => {
    if (host.draft(RETURN) !== undefined && ((shown && !stale) || host.off))
      void comeBack(host, root);
  });
  const open = (id: string) => openAccount(host, id);
</script>

{#snippet group(title: string, total: string, rows: MoneyHolding[], note = '')}
  {#if rows.length || note}
    <section class="tx-bgroup" aria-label={title}>
      <header>
        <h2>{title}</h2>
        {#if rows.length && total}<span><Est said={total} /></span>{/if}
      </header>
      {#if rows.length}
        <div class="surface tx-brows">
          {#each rows as holding (holding.id)}
            <div class="tx-acc">
              <AccountRow {holding} {today} {open} unfolded={folds.includes(holding.id)} unfold={() => toggle(holding.id)} />
              {#if holding.group && folds.includes(holding.id)}
                <AccountMembers {holding} {today} {open} older={folds.includes(`older:${holding.id}`)} showOlder={() => toggle(`older:${holding.id}`)} />
              {/if}
            </div>
          {/each}
        </div>
      {/if}
      {#if note}<p class="quiet">{note}</p>{/if}
    </section>
  {/if}
{/snippet}

<div class="tx-bal" bind:this={root} onclickcapture={pressed(host)}>
  <div class="tx-net">
    <div class="tx-when" role="group" aria-label="Day shown">
      <button type="button" class="ibtn boxed" aria-label="Month end before" title="Month end before" aria-disabled={!before} onclick={() => before && goDay(before)}><Icon name="back" /></button>
      <input class="field" type="date" aria-label="Day" min={FIRST} max={today} value={day} aria-invalid={wrong ? true : undefined} onkeydown={key} onpointerdown={() => (typing = false)} onchange={(e) => !typing && commit(e.currentTarget)} onblur={(e) => commit(e.currentTarget)} {@attach putBack(undo)} />
      <button type="button" class="ibtn boxed" aria-label="Month end after" title="Month end after" aria-disabled={!after} onclick={() => after && goDay(after)}><Icon name="chevron" /></button>
      <button type="button" class="btn today" aria-pressed={day === today} onclick={() => goDay(today)}>Today</button>
      <p class="err" role="alert">{wrong}</p>
    </div>
    {#if shown}
      {@const said = dayLong(shown.day, today)}
      <section class="tx-netbox" aria-label="Net balance on {said}">
        <h2>{label} {shown.day === today ? 'today' : `on ${said}`}</h2>
        <p class="tx-netfig" class:unknown={shown.net === null}>
          <span {@attach shrinkToFit}><Est said={shown.net === null ? 'Not known' : approx(rupees(shown.net), shown.estimated)} /></span>
        </p>
        {#if shown.afterCards}
          <p class="tx-after"><AfterCards after={shown.afterCards} /></p>
        {/if}
        <p class="say" aria-live="polite">{sentence}</p>
        {#if shown.unknown.length}
          <p class="sub">No balance is known for {names(shown.unknown)} on this day. Not in net.</p>
        {/if}
      </section>
      {#if points.length > 1}
        <div class="tx-netline">
          <LineChart label="Net balance over the last twelve months" about={data.balancesOf} make={chart} phone={host.phone} {touch} noun="a month" open={goDay} />
        </div>
      {/if}
    {:else}
      <p class="quiet" role="status">{host.off ? 'That is not in the saved copy.' : 'Reading your accounts'}</p>
    {/if}
  </div>
  {#if shown}
    <div class="tx-groups">
      {@render group('Bank accounts', approx(rupees(shown.held), shown.estimated), shown.bank)}
      {@render group('Cards', owed(shown.owed, shown.cards), shown.cards, noCardAmount)}
      {@render group('Loans', owed(loans(shown.loans), shown.loans), shown.loans)}
      {@render group('Older accounts', '', shown.old, shown.old.length ? stopped : '')}
    </div>
  {/if}
</div>
