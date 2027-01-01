<!-- Transactions: what waits, then Analysis, the list, Accounts or one account's page. -->
<script lang="ts">
  import { untrack } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import { useApp } from '../../shell/store.svelte';
  import { type MoneyData, NEW } from './adapter';
  import AccountPage from './AccountPage.svelte';
  import Accounts from './Accounts.svelte';
  import Analysis from './Analysis.svelte';
  import { stepBack, toPlace } from './go';
  import List from './List.svelte';
  import { hasMail, openMail, unavailable } from './mail-link';
  import { whileBusy } from './polling.svelte';
  import { lower } from './seen.svelte';
  import SendersLine from './SendersLine.svelte';
  import Status from './Status.svelte';
  import { hideTip } from '../../lib/tip';
  import { addFiles, uploadsOf } from './uploads.svelte';
  import { viewOf } from './view';

  let { host }: { host: ScreenHost } = $props();
  const app = useApp();
  const data = $derived(host.data<MoneyData>());
  const overview = $derived(data.overview);
  const view = $derived(viewOf(host.view()));

  let width = $state(0);
  /** Room for the list and one payment side by side. */
  const WIDE = 660;
  const wide = $derived(!host.phone && (width || window.innerWidth) >= WIDE);

  const page = $derived(view.place === 'accounts' && !!view.open);
  // Back leaves an account's page, or returns to where a press led from. One way back for both,
  // told apart when pressed: one withdrawn as the other is given would take it along.
  const backed = $derived(page || !!view.from);
  $effect(() => {
    if (backed) return untrack(() => host.wayBack(() => stepBack(host)));
  });

  // Reading and setting up move on by themselves.
  const busy = $derived(
    !!overview && (!!overview.reading.now || overview.reader.state === 'setting_up'),
  );
  whileBusy(app, () => busy && !host.off);
  // Fewer to decide than were seen: one found later is news again.
  $effect(() => {
    const count = overview?.newSenders;
    if (count !== undefined) untrack(() => lower(count));
  });
  $effect(() => hideTip);
  $effect(() => {
    void view.place;
    hideTip();
  });

  const uploads = $derived(uploadsOf(app));
  let over = $state(false);
  const files = (e: DragEvent) => !!e.dataTransfer?.types.includes('Files');
  const droppable = $derived(!host.off && !host.phone && !app.layers.length);
  function dragover(e: DragEvent) {
    if (!files(e) || !droppable) return;
    e.preventDefault();
    over = true;
  }
  function drop(e: DragEvent) {
    over = false;
    if (!files(e) || !droppable) return;
    e.preventDefault();
    void addFiles(app, [...e.dataTransfer!.files]);
  }

  function keys(e: KeyboardEvent) {
    if (e.key !== '/' || e.metaKey || e.ctrlKey || app.layers.length) return;
    const at = e.target as HTMLElement;
    if (at.matches?.('input, textarea, select')) return;
    e.preventDefault();
    if (view.place !== 'transactions') toPlace(host, 'transactions');
    let tries = 20;
    const focus = () => {
      const field = document.getElementById('tx-search');
      if (field) field.focus();
      else if (--tries) setTimeout(focus, 20);
    };
    focus();
  }

  /** Why Mail could not give, where it is a module here. */
  const why = $derived(hasMail(app) ? unavailable(app) : null);
  const empty = $derived(
    !!overview && overview.empty && !overview.stops.length && !overview.reading.now && !uploads.sending,
  );
</script>

<svelte:window ondragover={dragover} ondrop={drop} ondragleave={(e) => !e.relatedTarget && (over = false)} onkeydowncapture={keys} />

<div class="tx" class:filled={wide && view.place === 'transactions' && !overview?.empty} bind:clientWidth={width}>
  {#if !overview}
    <p class="quiet" role="status">{host.off ? 'That is not in the saved copy.' : 'Reading your transactions'}</p>
  {:else}
    <Status {host} />
    {#if view.place === 'analysis' && overview.newSenders}
      <SendersLine count={overview.newSenders} {host} />
    {/if}
    {#if empty}
      <div class="tx-blank surface">
        <span class="tx-big" aria-hidden="true"><Icon name="file" /></span>
        <h2>No statements yet</h2>
        <p>Add your bank and card statements as PDF, XLS, XLSX or CSV files. Your spending shows here as soon as the first one is in.</p>
        <div class="actions">
          <button type="button" class="btn primary" disabled={host.off} onclick={() => host.open(NEW)}>Add statement files</button>
          {#if hasMail(app) && !why}
            <button type="button" class="btn" onclick={() => host.openSettings('mail')}>Get statements from Mail</button>
          {/if}
        </div>
        {#if why}
          <p class="sub">Statements can also come from Mail. {why}</p>
          <button type="button" class="btn" onclick={() => openMail(app)}>Open Mail’s settings</button>
        {/if}
      </div>
    {:else if overview.empty}
      <p class="quiet">Your spending shows here once a statement is in.</p>
    {:else if view.place === 'transactions'}
      <List {host} {view} {wide} />
    {:else if page}
      {#key view.open}<AccountPage {host} {view} {wide} />{/key}
    {:else if view.place === 'accounts'}
      <Accounts {host} {view} />
    {:else}
      <Analysis {host} {view} {wide} />
    {/if}
  {/if}
</div>
{#if over}
  <div class="tx-drop" aria-hidden="true"><div><Icon name="file" /><b>Drop to add</b></div></div>
{/if}
