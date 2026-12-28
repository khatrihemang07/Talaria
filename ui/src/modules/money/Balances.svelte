<!-- What was held and owed on one day: a figure, a sentence and lists. -->
<script lang="ts">
  import { shrinkToFit } from '../../lib/design/fit';
  import Icon from '../../lib/design/Icon.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import { dayWanted, type MoneyData } from './adapter';
  import BalanceRow from './BalanceRow.svelte';
  import { balanceSaid, dayLong, names, rupees } from './format';
  import { openAccount } from './go';
  import OlderAccounts from './OlderAccounts.svelte';
  import type { MoneyBalance } from './types';
  import type { View } from './view';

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
  const goDay = (to: string) => host.setView({ day: to });
  const later = $derived(
    balances?.later && balances.later > today ? today : (balances?.later ?? null),
  );
  const after = $derived(later && later !== day ? later : null);
  const before = $derived(balances?.earlier ?? null);
  function typed(value: string) {
    if (value >= FIRST && value <= today) goDay(value);
  }

  const label = $derived.by(() => {
    if (!shown || shown.net === null) return 'Net balance';
    if (shown.behind.length) return 'Net balance, last known';
    return shown.unknown.length ? 'Net balance, incomplete' : 'Net balance';
  });
  const sentence = $derived.by(() => {
    if (!shown) return '';
    if (shown.net === null)
      return shown.old.length && !shown.unknown.length
        ? 'No account has a recent enough statement.'
        : 'No statement goes back this far.';
    const held = `Held ${rupees(shown.held)}`;
    if (shown.owed > 0) return `${held}, less ${rupees(shown.owed)} owed on cards.`;
    if (shown.owed < 0) return `${held}, and ${rupees(-shown.owed)} in credit on cards.`;
    return `${held}. Nothing was owed on cards.`;
  });
  const sum = (lines: MoneyBalance[]) => lines.reduce((n, l) => n + l.balance.amount, 0);
  const owedSaid = (amount: number) =>
    `${balanceSaid({ amount, owed: true })}${amount >= 0 ? ' owed' : ''}`;

  const open = (line: MoneyBalance, anchor: HTMLElement) => openAccount(host, line, day, anchor);
  const older = () =>
    host.panel({ kind: 'modal', label: 'Older accounts', component: OlderAccounts });
</script>

{#snippet group(title: string, total: string, lines: MoneyBalance[])}
  {#if lines.length}
    <section class="tx-bgroup" aria-label={title}>
      <header>
        <h2>{title}</h2>
        <span>{total}</span>
      </header>
      <div class="surface tx-brows">
        {#each lines as line (line.accounts[0]!.id)}
          <BalanceRow {line} {today} {open} />
        {/each}
      </div>
    </section>
  {/if}
{/snippet}

<div class="tx-bal">
  <div class="tx-net">
    <div class="tx-when" role="group" aria-label="Day shown">
      <button type="button" class="ibtn boxed" aria-label="Month end before" title="Month end before" aria-disabled={!before} onclick={() => before && goDay(before)}><Icon name="back" /></button>
      <input class="field" type="date" aria-label="Day" min={FIRST} max={today} value={day} onchange={(e) => typed(e.currentTarget.value)} />
      <button type="button" class="ibtn boxed" aria-label="Month end after" title="Month end after" aria-disabled={!after} onclick={() => after && goDay(after)}><Icon name="chevron" /></button>
      <button type="button" class="btn today" aria-pressed={day === today} onclick={() => goDay(today)}>Today</button>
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
          <p class="warn"><Icon name="warn" /><span>Not counted: {names(shown.unknown)}, with no statement this far back.</span></p>
        {/if}
      </section>
    {:else}
      <p class="quiet" role="status">{host.off ? 'That is not in the saved copy.' : 'Reading your balances'}</p>
    {/if}
  </div>
  {#if shown}
    <div class="tx-groups">
      {@render group('Bank accounts', rupees(shown.held), shown.bank)}
      {@render group('Cards', owedSaid(shown.owed), shown.cards)}
      {@render group('Loans, not in net', owedSaid(sum(shown.loans)), shown.loans)}
      {#if shown.old.length}
        <button type="button" class="surface tx-older-row" aria-haspopup="dialog" onclick={older}>
          <span class="grow">Older accounts, not in net</span>
          <span>{shown.old.length}</span>
          <Icon name="chevron" />
        </button>
      {/if}
    </div>
  {/if}
</div>
