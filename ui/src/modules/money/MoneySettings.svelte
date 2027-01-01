<!--
  What Transactions holds. The page says how the statement reader stands and leads to a subpage
  each for statements, saved passwords and categories.
-->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import LinkRow from '../../settings/LinkRow.svelte';
  import { screenHost } from '../../shell/screen-host';
  import { SETTING } from '../../shell/setting-names';
  import { modulePane } from '../../shell/settings-index';
  import { useApp } from '../../shell/store.svelte';
  import Categories from './Categories.svelte';
  import FromMail from './FromMail.svelte';
  import { hasMail, MAIL_SETTING } from './mail-link';
  import type { MoneyData } from './adapter';
  import { plural } from './format';
  import Passwords from './Passwords.svelte';
  import { reading } from './reading.svelte';
  import Statements from './Statements.svelte';
  import type { MoneyHoldings } from './types';

  let { subpage, rest }: { subpage: string | null; rest?: Snippet<[string[]?]> } = $props();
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
      statements: h.statements.length ? plural(h.statements.length, 'statement') : 'None yet',
      passwords: h.passwords.length ? plural(h.passwords.length, 'password') : 'None saved',
      categories: plural(h.categories.filter((c) => c.category.id !== 'unsorted').length, 'category', 'categories'),
    },
  );
  const overview = $derived((app.data.money as MoneyData | undefined)?.overview);
  const fromMail = $derived(
    !overview?.fromMail ? 'Off' : overview.newSenders ? `${plural(overview.newSenders, 'sender')} to choose` : 'On',
  );
  const PARTS = [
    ['statements', SETTING.moneyStatements],
    ['passwords', SETTING.moneyPasswords],
    ['categories', SETTING.moneyCategories],
  ] as const;
</script>

{#if subpage === 'mail'}
  <FromMail {host} />
{:else if !h || !summary}
  <p class="sub" role="status">{app.away ? 'Shown when your Mac answers.' : 'Reading'}</p>
  {#if !subpage}{@render rest?.([MAIL_SETTING])}{/if}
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
  {@render rest?.([MAIL_SETTING])}
  {#if overview?.guessing?.trouble}
    <div class="group">
      <div class="set">
        <div class="l" role="status">
          <b>Categories are not being guessed</b>
          <small>{overview.guessing.trouble}</small>
        </div>
        <button type="button" class="btn" onclick={() => app.openSettings('ai')}>AI settings</button>
      </div>
    </div>
  {:else if overview?.guessing?.asking}
    <p class="sub" role="status">AI is guessing what some shops sell.</p>
  {/if}
  <div class="group">
    {#if hasMail(app)}
      <LinkRow to={modulePane('money', 'mail')} name={SETTING.moneyMail} summary={fromMail} />
    {/if}
    {#each PARTS as [part, name] (part)}
      <LinkRow to={modulePane('money', part)} {name} summary={summary[part]} />
    {/each}
  </div>
{/if}
