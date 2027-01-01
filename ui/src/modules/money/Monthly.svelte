<!-- What goes out every month, with twelve months of dots, and the payee pressed beside it. -->
<script lang="ts">
  import { untrack } from 'svelte';
  import { shrinkToFit } from '../../lib/design/fit';
  import Icon from '../../lib/design/Icon.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import { type MoneyData, payeeId } from './adapter';
  import Face from './Face.svelte';
  import { monthFull, monthName, plural, rupees, shortMonth } from './format';
  import { PAYEE, SELECTED, showList, showPayee } from './go';
  import { colourOf, find } from './looks';
  import PayeeDetail from './PayeeDetail.svelte';
  import { reading } from './reading.svelte';
  import type { MoneyDot, MoneyMonthlyRow, MoneyPayee, MoneyRow } from './types';

  let { host, wide }: { host: ScreenHost; wide: boolean } = $props();
  const data = $derived(host.data<MoneyData>());
  const categories = $derived(data.overview?.categories ?? []);
  const monthly = $derived(data.monthly);
  const all = $derived(monthly?.groups.flatMap((g) => g.rows) ?? []);
  const selected = $derived.by(() => {
    const wanted = host.draft(PAYEE);
    return all.some((r) => r.face.id === wanted) ? wanted! : null;
  });
  const payee = reading<MoneyPayee>(
    () => (wide ? selected : null),
    () => host.data(),
    (id) => host.query('payee', { id }),
  );
  let kept = $state.raw<MoneyPayee>();
  $effect(() => {
    if (payee.value) kept = payee.value;
  });
  const shown = $derived(selected ? (payee.value ?? kept) : undefined);

  const SEEN: Record<MoneyDot, string> = {
    seen: 'seen',
    missed: 'not seen',
    unknown: 'not in yet',
    before: 'before the first',
  };
  const said = (row: MoneyMonthlyRow) =>
    `Seen in ${plural(row.dots.filter((d) => d === 'seen').length, 'month')} of the last ${row.dots.length}`;

  function open(row: MoneyMonthlyRow) {
    const id = row.face.id!;
    if (wide) return host.setDraft(PAYEE, id);
    host.open(payeeId(id), { keys: () => all.map((r) => payeeId(r.face.id!)) });
  }
  function go(row: MoneyRow) {
    host.setDraft(SELECTED, row.id);
    showList(host, { at: row.date.slice(0, 7) });
  }
  /** The pane goes, and the row that opened it has the keyboard again. */
  let list = $state<HTMLElement>();
  function close() {
    const key = `money:${payeeId(selected!)}`;
    host.setDraft(PAYEE, undefined);
    list?.querySelector<HTMLElement>(`[data-key="${key}"] button`)?.focus({ preventScroll: true });
  }
  // Escape and Back close the pane before they leave the screen.
  const paned = $derived(wide && !!selected);
  $effect(() => {
    if (paned) return untrack(() => host.wayBack(close));
  });
</script>

{#if !monthly}
  <p class="quiet" role="status">{host.off ? 'That is not in the saved copy.' : 'Reading what repeats'}</p>
{:else if !all.length}
  <div class="tx-blank surface">
    <h2>Nothing repeats yet</h2>
    <p>A payment shows here once it has come about once a month, three months running.</p>
  </div>
{:else}
  <div class="tx-split" class:wide={wide && !!selected}>
    <section class="tx-listpane surface" aria-label="What repeats" bind:this={list}>
      <div class="ltop sum">
        <div>
          <h2 class="tx-eyebrow">Goes out every month</h2>
          <p class="tx-figure small">About <span {@attach shrinkToFit}>{rupees(monthly.total)}</span></p>
        </div>
        {#if monthly.month}<p class="sub">{monthly.seen} of {monthly.of} seen in {monthName(monthly.month)}</p>{/if}
      </div>
      <div class="tx-mhead" aria-hidden="true">
        <span class="tx-dots">
          {#each monthly.months as m (m)}<i class:cur={m === monthly.month}>{shortMonth(m).charAt(0)}</i>{/each}
        </span>
      </div>
      <div class="lscroll">
        {#each monthly.groups as group (group.name)}
          <h3 class="tx-day grp"><span>{group.name}</span><span>{rupees(group.total)} a month</span></h3>
          <div class="list">
            {#each group.rows as row (row.face.id)}
              {@const on = wide && row.face.id === selected}
              <div class="item" data-key="money:{payeeId(row.face.id!)}" data-list="all">
                <button type="button" class="hit tx-mrow" class:on aria-current={on || undefined} style:--c={colourOf(find(categories, row.category)?.colour)} onclick={() => open(row)} onfocus={() => wide && selected && host.setDraft(PAYEE, row.face.id!)}>
                  <Face face={row.face} {categories} category={row.category} />
                  <span class="who">
                    <b class="tx-cut">{row.face.name}</b>
                    <small class="tx-cut">{row.day}</small>
                  </span>
                  <span class="tx-dots" role="img" aria-label={said(row)}>
                    {#each row.dots as dot, i (i)}
                      <i class={dot} title="{monthFull(monthly.months[i]!)}, {SEEN[dot]}"></i>
                    {/each}
                  </span>
                  <span class="ma">
                    <b>{rupees(row.amount)}</b>
                    {#if row.note}<small>{row.note}</small>{/if}
                  </span>
                </button>
              </div>
            {/each}
          </div>
        {/each}
      </div>
    </section>
    {#if wide && selected}
      <section class="tx-pane surface" aria-label="Selected payee">
        <button type="button" class="ibtn tx-shut" aria-label="Close" onclick={close}><Icon name="close" /></button>
        {#if shown}
          {#key shown.face.id}<PayeeDetail payee={shown} {host} {go} all={(id, name) => showPayee(host, id, name)} />{/key}
        {:else}
          <p class="sub tx-nodetail">{payee.failed ? 'That is not in the saved copy.' : 'Reading'}</p>
        {/if}
      </section>
    {/if}
  </div>
{/if}
