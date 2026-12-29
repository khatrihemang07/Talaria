<!-- One job: a row of the table, or a short card on a phone. A press anywhere opens its window. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import RowAction, { type Order } from './RowAction.svelte';
  import type { ApplyRow } from './types';
  import type { Column } from './view';
  import type { ApplyData } from './adapter';
  import { cellOf, markOf, money, titleOf, underTitle, when } from './words';

  let {
    host,
    row,
    columns,
    needs,
    cards,
    priced,
    ticked,
    ontick,
    order,
    dragged,
    landing,
  }: {
    host: ScreenHost;
    row: ApplyRow;
    columns: Column[];
    /** The jobs that wait, which the window steps through. */
    needs: () => string[];
    cards: boolean;
    /** A card says its AI cost, the list being sorted by it. */
    priced: boolean;
    /** Null where a job cannot be ticked. */
    ticked: boolean | null;
    ontick: () => void;
    order: Order | null;
    dragged: boolean;
    landing: boolean;
  } = $props();

  /** What was running when the Mac was last heard from may not be now. */
  const stale = $derived(host.off && row.state === 'running');
  const mark = $derived(
    stale ? { label: 'Was applying', tone: 'plain' as const, icon: 'apply' as const } : markOf(row),
  );
  const open = () => host.open(row.id, row.stage === 'needs_you' ? { keys: needs } : undefined);
  /** A press on the row itself is a press on its title. */
  function pressed(e: MouseEvent) {
    if (!(e.target as Element).closest('button, label, input, .grip')) open();
  }
  const today = $derived(host.data<ApplyData>().list?.today ?? host.now.date);
  const updated = $derived(row.state === 'running' && !stale ? 'Now' : when(row.at, today));
</script>

{#snippet tickBox()}
  <label class="tick"><input type="checkbox" checked={ticked} aria-label="Select {titleOf(row)}{row.company ? ` at ${row.company}` : ''}" onchange={ontick} /></label>
{/snippet}

{#snippet state()}
  <span class="st {mark.tone}"><Icon name={mark.icon} /><span>{mark.label}</span></span>
{/snippet}

{#if cards}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="mrow item" class:ticking={ticked !== null} class:dragged class:landing data-row={row.id} data-key="apply:{row.id}" data-list="all" onclick={pressed}>
    {#if ticked !== null}{@render tickBox()}{/if}
    <button type="button" class="hit jmain" aria-haspopup="dialog" onclick={open}>
      <b>{titleOf(row)}</b>
      <span class="co">{underTitle(row)}</span>
      <span class="say">{row.line}</span>
    </button>
    <div class="mfoot">
      {@render state()}
      <span class="quiet2">{updated}</span>
      {#if priced && row.usd}<span class="quiet2 num"><span class="sr">{'AI cost '}</span>{money(row.usd)}</span>{/if}
      <span class="grow"></span>
      <RowAction {host} {row} {order} {needs} />
    </div>
  </div>
{:else}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div class="tr item" role="row" tabindex="-1" class:dragged class:landing data-row={row.id} data-key="apply:{row.id}" data-list="all" onclick={pressed}>
    {#each columns as c (c.id)}
      <div class="td c-{c.id}" role="cell">
        {#if c.id === 'job'}
          {#if ticked !== null}{@render tickBox()}{/if}
          <button type="button" class="hit jmain" aria-haspopup="dialog" onclick={open}>
            <b>{titleOf(row)}</b>
            <span>{underTitle(row)}</span>
          </button>
        {:else if c.id === 'state'}
          {@render state()}
        {:else if c.id === 'line'}
          <span class="one" title={row.line}>{row.line}</span>
        {:else}
          <span class="one quiet2">{c.id === 'updated' ? updated : cellOf(row, c.id, today)}</span>
        {/if}
      </div>
    {/each}
    <div class="td c-act" role="cell"><RowAction {host} {row} {order} {needs} /></div>
  </div>
{/if}
