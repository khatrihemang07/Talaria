<!-- What was held and owed on one day: a figure, a sentence and lists. -->
<script lang="ts">
  import { shrinkToFit } from '../../lib/design/fit';
  import Icon from '../../lib/design/Icon.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import { dayWanted, type MoneyData } from './adapter';
  import BalanceRow from './BalanceRow.svelte';
  import { dayLong, names, owedSaid, rupees } from './format';
  import { comeBack, openAccount, pressed, RETURN } from './go';
  import OlderAccounts from './OlderAccounts.svelte';
  import { putBack, setDay } from './put-back';
  import type { MoneyBalance } from './types';
  import { dayRefused, type View } from './view';

  let { host, view }: { host: ScreenHost; view: View } = $props();
  const data = $derived(host.data<MoneyData>());
  const balances = $derived(data.balances);
  const wanted = $derived(dayWanted(view, data.overview?.month?.month));
  /** What is held here is of another day than the one asked for. */
  const stale = $derived(!balances || data.balancesOf !== wanted);
  const today = $derived(balances?.today ?? host.now.date);
  // While another day is read, the last stays; away from the Mac, it is not passed off as this.
  const shown = $derived(balances && !(stale && host.off) ? balances : null);
  const day = $derived(!stale ? balances!.day : wanted > today ? today : wanted);

  const FIRST = '2000-01-01';
  /** Why the day typed was not taken. */
  let wrong = $state('');
  const goDay = (to: string) => {
    wrong = '';
    host.setView({ day: to });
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

  const label = $derived.by(() => {
    if (!shown || shown.net === null) return 'Net balance';
    // One word with the Overview's tile; the lines below say what is missing or old.
    return shown.behind.length || shown.unknown.length ? 'Net balance, incomplete' : 'Net balance';
  });
  const sentence = $derived.by(() => {
    if (!shown) return '';
    if (shown.net !== null) return 'Held in your bank accounts. Cards and loans are not in it.';
    const silent = shown.old.some((l) => l.accounts.some((a) => a.kind === 'bank'));
    return silent && !shown.unknown.length
      ? 'No bank account has a recent enough statement.'
      : 'No bank balance is known for this day.';
  });
  const noCardAmount = $derived(
    shown?.unknownCards.length
      ? `No amount is known for ${names(shown.unknownCards)} on this day.`
      : '',
  );
  const sum = (lines: MoneyBalance[]) => lines.reduce((n, l) => n + l.balance.amount, 0);
  const onCards = (amount: number) => owedSaid({ amount, owed: true });

  let root = $state<HTMLElement>();
  $effect(() => {
    if (host.draft(RETURN) !== undefined && ((shown && !stale) || host.off))
      void comeBack(host, root);
  });

  const open = (line: MoneyBalance, anchor: HTMLElement) => openAccount(host, line, day, anchor);
  const older = () =>
    host.panel({ kind: 'modal', label: 'Older accounts', component: OlderAccounts });
</script>

{#snippet group(title: string, total: string, lines: MoneyBalance[], note = '')}
  {#if lines.length || note}
    <section class="tx-bgroup" aria-label={title}>
      <header>
        <h2>{title}</h2>
        {#if lines.length}<span>{total}</span>{/if}
      </header>
      {#if lines.length}
        <div class="surface tx-brows">
          {#each lines as line (line.accounts[0]!.id)}
            <BalanceRow {line} {today} {open} />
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
        <h2>{label} on {said}</h2>
        <p class="tx-netfig" class:unknown={shown.net === null}>
          <span {@attach shrinkToFit}>{shown.net === null ? 'Not known' : rupees(shown.net)}</span>
        </p>
        <p class="say" aria-live="polite">{sentence}</p>
        {#if shown.behind.length}
          <p class="warn"><Icon name="warn" /><span>Behind: {names(shown.behind)}. Each shows its last known amount and date.</span></p>
        {/if}
        {#if shown.unknown.length}
          <p class="warn"><Icon name="warn" /><span>No balance is known for {names(shown.unknown)} on this day. Not in net.</span></p>
        {/if}
      </section>
    {:else}
      <p class="quiet" role="status">{host.off ? 'That is not in the saved copy.' : 'Reading your balances'}</p>
    {/if}
  </div>
  {#if shown}
    <div class="tx-groups">
      {@render group('Bank accounts', rupees(shown.held), shown.bank)}
      {@render group('Cards, not in net', onCards(shown.owed), shown.cards, noCardAmount)}
      {@render group('Loans, not in net', onCards(sum(shown.loans)), shown.loans)}
      {#if shown.old.length}
        <button type="button" class="surface tx-older-row" data-at="older" aria-haspopup="dialog" onclick={older}>
          <span class="grow">Older accounts, not in net</span>
          <span>{shown.old.length}</span>
          <Icon name="chevron" />
        </button>
      {/if}
    </div>
  {/if}
</div>
