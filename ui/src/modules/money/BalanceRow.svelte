<!-- What one account, or one bill of several cards, held or was owed. Pressing it lists it. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import type { IconName } from '../../lib/design/icons';
  import { balanceSaid, dayBrief, names } from './format';
  import type { MoneyBalance } from './types';

  let {
    line,
    today,
    open,
  }: {
    line: MoneyBalance;
    today: string;
    open: (line: MoneyBalance, anchor: HTMLElement) => void;
  } = $props();

  const kind = $derived(line.accounts[0]!.kind);
  const icon = $derived<IconName>(kind === 'bank' ? 'bank' : kind === 'card' ? 'card' : 'house');
  const shared = $derived(line.accounts.length > 1);
  const title = $derived(names(line.accounts.map((a) => a.name)));
  const endings = $derived(line.endings.flatMap((e) => (e ? [`·· ${e}`] : [])).join(' and '));
  const spoken = $derived(line.endings.filter(Boolean).join(' and '));
  const workedOut = $derived(!line.asOf && line.balance.workedOut);
  const notes = $derived(
    [
      shared ? [endings, 'one bill'].filter(Boolean).join(', ') : endings,
      workedOut ? 'worked out from payments' : '',
    ]
      .filter(Boolean)
      .join(' · '),
  );
  const last = $derived(line.asOf ? `Last known ${dayBrief(line.asOf, today)}` : '');
  const said = $derived(
    [
      title,
      spoken ? `ending ${spoken}` : '',
      shared ? 'one bill' : '',
      `${balanceSaid(line.balance)}${line.balance.owed && line.balance.amount >= 0 ? ' owed' : ''}`,
      last.replace('Last', 'last'),
      workedOut ? 'worked out from payments' : '',
    ]
      .filter(Boolean)
      .join(', '),
  );
</script>

<button type="button" class="tx-brow" data-at="line-{line.accounts[0]!.id}" aria-label="{said}. {shared ? 'Choose a card' : 'Show payments'}" aria-haspopup={shared ? 'dialog' : undefined} onclick={(e) => open(line, e.currentTarget)}>
  <span class="tx-btile" class:stone={kind !== 'bank'} aria-hidden="true"><Icon name={icon} /></span>
  <span class="who">
    <b>{title}</b>
    <small>{notes}</small>
    {#if last}<small class="late">{last}</small>{/if}
  </span>
  <span class="amt">{balanceSaid(line.balance)}</span>
  <span class="chev" aria-hidden="true"><Icon name="chevron" /></span>
</button>
