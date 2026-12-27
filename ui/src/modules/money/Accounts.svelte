<!-- The accounts the statements are about. A name is changed where it stands. -->
<script lang="ts">
  import type { ScreenHost } from '../../lib/modules/types';
  import { SETTING } from '../../shell/setting-names';
  import { dayShort, plural } from './format';
  import type { MoneyAccount } from './types';

  let { accounts, host }: { accounts: MoneyAccount[]; host: ScreenHost } = $props();
  const KINDS = { bank: 'Bank account', card: 'Card', loan: 'Loan' };
  const covered = (d: string) => `${dayShort(d)} ${d.slice(0, 4)}`;

  function rename(input: HTMLInputElement, account: MoneyAccount) {
    const name = input.value.trim();
    if (!name) input.value = account.name;
    else if (name !== account.name) void host.act('rename_account', { id: account.id, name });
  }
</script>

<div class="group" data-set={SETTING.moneyAccounts}>
  <h3 class="sr">Accounts</h3>
  {#each accounts as a (a.id)}
    <div class="set col">
      <input class="field" aria-label="Name of {a.name}" value={a.name} maxlength="60" readonly={host.off} onchange={(e) => rename(e.currentTarget, a)} />
      <div class="l">
        <small>{KINDS[a.kind]}{a.ending ? `, ending ${a.ending}` : ''}. {plural(a.transactions, 'transaction')}{a.from && a.to ? `, ${covered(a.from)} to ${covered(a.to)}` : ''}.</small>
        {#if a.gap}<small class="tx-warn">{a.gap}</small>{/if}
      </div>
    </div>
  {:else}
    <p class="sub">Accounts appear once a statement is read.</p>
  {/each}
</div>
