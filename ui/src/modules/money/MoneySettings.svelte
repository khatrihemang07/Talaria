<!--
  What Transactions holds. The page says how the statement reader stands and leads to a subpage
  each for accounts, statements, saved passwords and categories.
-->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import LinkRow from '../../settings/LinkRow.svelte';
  import { screenHost } from '../../shell/screen-host';
  import { SETTING } from '../../shell/setting-names';
  import { modulePane } from '../../shell/settings-index';
  import { useApp } from '../../shell/store.svelte';
  import Accounts from './Accounts.svelte';
  import Categories from './Categories.svelte';
  import { plural } from './format';
  import Passwords from './Passwords.svelte';
  import { reading } from './reading.svelte';
  import Statements from './Statements.svelte';
  import type { MoneyHoldings } from './types';

  let { subpage, rest }: { subpage: string | null; rest?: Snippet } = $props();
  const app = useApp();
  const host = screenHost(app, 'money');
  const holdings = reading<MoneyHoldings>(
    () => 'holdings',
    () => app.data.money,
    () => host.query('holdings', null),
  );
  const h = $derived(holdings.value);

  const summary = $derived(
    h && {
      accounts: h.accounts.map((a) => a.name).join(', ') || 'None yet',
      statements: h.statements.length ? plural(h.statements.length, 'statement') : 'None yet',
      passwords: h.passwords.length ? plural(h.passwords.length, 'password') : 'None saved',
      categories: plural(h.categories.filter((c) => c.category.id !== 'unsorted').length, 'category', 'categories'),
    },
  );
  const gaps = $derived(h?.accounts.filter((a) => a.gap).length ?? 0);
  const PARTS = [
    ['accounts', SETTING.moneyAccounts],
    ['statements', SETTING.moneyStatements],
    ['passwords', SETTING.moneyPasswords],
    ['categories', SETTING.moneyCategories],
  ] as const;
</script>

{#if !h || !summary}
  <p class="sub" role="status">{app.offline ? 'Shown when your Mac answers.' : 'Reading'}</p>
  {#if !subpage}{@render rest?.()}{/if}
{:else if subpage === 'accounts'}
  <Accounts accounts={h.accounts} {host} />
{:else if subpage === 'statements'}
  <Statements statements={h.statements} {host} />
{:else if subpage === 'passwords'}
  <Passwords passwords={h.passwords} {host} />
{:else if subpage === 'categories'}
  <Categories categories={h.categories} {host} />
{:else}
  {#if h.reader.state !== 'ready'}
    <div class="group">
      <div class="set">
        <div class="l">
          <b>{h.reader.state === 'setting_up' ? 'Setting up the statement reader' : 'The statement reader could not be set up'}</b>
          <small>{h.reader.state === 'setting_up' ? 'This needs the internet once.' : h.reader.reason}</small>
        </div>
        {#if h.reader.state === 'failed'}
          <button type="button" class="btn" disabled={host.off} onclick={() => host.act('set_up_again', null)}>Try again</button>
        {/if}
      </div>
    </div>
  {/if}
  {@render rest?.()}
  <div class="group">
    {#each PARTS as [part, name] (part)}
      <LinkRow to={modulePane('money', part)} {name} summary={part === 'accounts' && gaps ? `${summary[part]}. Something is missing.` : summary[part]} />
    {/each}
  </div>
{/if}
