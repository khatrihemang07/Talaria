<!-- Every transaction, by day, with the one chosen beside it where there is room. -->
<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { SvelteSet } from 'svelte/reactivity';
  import Icon from '../../lib/design/Icon.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import type { MoneyData } from './adapter';
  import Detail from './Detail.svelte';
  import Face from './Face.svelte';
  import Filters from './Filters.svelte';
  import { balanceSaid, besideSaid, dayName, plural, rupees } from './format';
  import { useApp } from '../../shell/store.svelte';
  import { INTO_LIST, type Other, SELECTED, showPayee } from './go';
  import Picker from './Picker.svelte';
  import { reading } from './reading.svelte';
  import Row from './Row.svelte';
  import type {
    MoneyBalances,
    MoneyDay,
    MoneyList,
    MoneyOverview,
    MoneyRow,
    MoneyTransaction,
  } from './types';
  import { EVERYTHING, listInput, type View } from './view';

  let { host, view, wide }: { host: ScreenHost; view: View; wide: boolean } = $props();
  const app = useApp();
  /** A finger has no hover, so ticking is a mode there: by the pointer, never by the width. */
  const touch = $derived(
    app.device.platform === 'android' || !!window.matchMedia?.('(pointer: coarse)').matches,
  );
  let selecting = $state(false);
  const data = $derived(host.data<MoneyData>());
  const categories = $derived(data.overview?.categories ?? []);
  const list = $derived(data.list);
  const stale = $derived(
    data.asked !== JSON.stringify(listInput(view, data.overview?.month?.month)),
  );

  /** The year is said wherever days of more than one month may be listed: of the rows that are
      here, which are not yet those of a choice just made. */
  const years = $derived.by(() => {
    const asked = JSON.parse(data.asked || '{}') as { month?: string };
    return !asked.month;
  });

  // The list of one whole month, with nothing else filtered or searched, has that month's sum,
  // which the engine tells apart from what was spent.
  const whole = $derived.by(() => {
    const asked = JSON.parse(data.asked || '{}') as { month?: string };
    return Object.keys(asked).join() === 'month' ? (asked.month ?? null) : null;
  });
  const onOverview = $derived(whole === data.overview?.month?.month ? data.overview?.month : null);
  const another = reading<MoneyOverview>(
    () => (whole && !onOverview ? whole : null),
    () => host.data(),
    (month) => host.query('overview', { month }),
  );
  const apart = $derived.by(() => {
    const month = onOverview ?? another.value?.month;
    return list && month && month.month === whole ? besideSaid(list.out, month, categories) : '';
  });

  // A card that shares its bill has no balance of its own, which is said rather than left out.
  const lone = $derived.by(() => {
    if (!view.account || view.search || view.category || view.direction || view.payee) return null;
    const account = data.overview?.accounts.find((a) => a.id === view.account);
    const day = list?.days[0]?.date;
    if (account?.kind !== 'card' || !day || list!.days.some((d) => d.balance)) return null;
    return JSON.stringify({ account: account.id, day });
  });
  const billed = reading<MoneyBalances>(
    () => lone,
    () => host.data(),
    (key) => host.query('balances', { day: JSON.parse(key).day }),
  );
  const shared = $derived(
    !!billed.value &&
      [...billed.value.cards, ...billed.value.old].some(
        (l) => l.accounts.length > 1 && l.accounts.some((a) => a.id === view.account),
      ),
  );

  // Nothing listed for an account may be because it has nothing at all, which is asked.
  const empty = $derived(
    view.account && !view.category && !view.direction && !view.payee && !view.search && list && !list.days.length
      ? view.account
      : null,
  );
  const ever = reading<MoneyList>(
    () => empty,
    () => host.data(),
    (account) => host.query('transactions', { account }),
  );
  const none = $derived(
    empty && ever.value?.count === 0
      ? data.overview?.accounts.find((a) => a.id === empty)?.name
      : undefined,
  );

  // Pressed into from elsewhere: the keyboard goes to the chosen row, or the first.
  let section = $state<HTMLElement>();
  $effect(() => {
    if (!host.draft(INTO_LIST) || !list || stale || host.covered) return;
    // After a dialog that is closing has handed the focus back.
    setTimeout(() => {
      if (!section?.isConnected) return;
      host.setDraft(INTO_LIST, undefined);
      const row =
        section.querySelector<HTMLElement>('.tx-row .hit[tabindex="0"]') ??
        section.querySelector<HTMLElement>('.tx-row .hit, .tx-fold, .tx-none button');
      row?.focus({ preventScroll: true });
    });
  });

  const unfolded = (date: string) => !!host.draft(`money:unfold:${date}`);
  const unfold = (date: string) =>
    host.setDraft(`money:unfold:${date}`, unfolded(date) ? undefined : 'yes');

  /** A day's rows, with its small payments, two or more, as one. */
  type Entry = { row: MoneyRow } | { fold: MoneyRow[] };
  function entries(day: MoneyDay): Entry[] {
    const small = day.rows.filter((r) => r.small);
    if (small.length < 2) return day.rows.map((row) => ({ row }));
    const out: Entry[] = [];
    for (const row of day.rows) {
      if (!row.small) out.push({ row });
      else if (row === small[0]) out.push({ fold: small });
    }
    return out;
  }
  const shown = $derived(
    (list?.days ?? []).flatMap((day) =>
      entries(day).flatMap((e) => ('row' in e ? [e.row] : unfolded(day.date) ? e.fold : [])),
    ),
  );
  /** A payment pressed in the pane, awaited in the list, and whether by the keyboard. */
  let sought = $state.raw<(Other & { keys: boolean }) | null>(null);
  const selected = $derived.by(() => {
    const wanted = host.draft(SELECTED);
    if (wanted && (wanted === sought?.id || shown.some((r) => r.id === wanted))) return wanted;
    return (shown.find((r) => r.way === 'out') ?? shown[0])?.id ?? null;
  });

  const detail = reading<MoneyTransaction>(
    () => (wide ? selected : null),
    () => host.data(),
    (id) => host.query('transaction', { id }),
  );
  // The last one stays while the next is read, so the pane never blinks.
  let kept = $state.raw<MoneyTransaction>();
  $effect(() => {
    if (detail.value) kept = detail.value;
  });
  const t = $derived(selected && kept && (detail.value ?? (shown.some((r) => r.id === kept!.row.id) ? kept : undefined)));

  const checked = new SvelteSet<string>();
  // What is no longer listed is no longer ticked.
  $effect(() => {
    const ids = new Set(shown.map((r) => r.id));
    untrack(() => {
      for (const id of checked) if (!ids.has(id)) checked.delete(id);
    });
  });
  const picked = $derived(shown.filter((r) => checked.has(r.id)));
  const movable = $derived(picked.filter((r) => r.way === 'out' || r.way === 'refund'));
  const total = (way: 'out' | 'in') =>
    picked.filter((r) => r.way === way).reduce((sum, r) => sum + r.amount, 0);
  const check = (row: MoneyRow, on: boolean) => (on ? checked.add(row.id) : checked.delete(row.id));

  // Back leaves selecting before it leaves the list.
  $effect(() => {
    if (selecting) return untrack(() => host.wayBack(done));
  });

  /** The next page is asked for as the end comes near. */
  const next = $derived(list?.next ?? null);
  const nearEnd = (after: string | null) => (node: Element) => {
    if (!after || typeof IntersectionObserver === 'undefined') return;
    let asked = false;
    const watch = new IntersectionObserver(
      (seen) => {
        if (asked || host.off || !seen.some((s) => s.isIntersecting)) return;
        asked = true;
        host.showMore();
      },
      { rootMargin: '600px' },
    );
    watch.observe(node);
    return () => watch.disconnect();
  };

  let pane = $state<HTMLElement>();
  const select = (row: MoneyRow) => {
    if (wide) host.setDraft(SELECTED, row.id);
  };
  // The button goes with the empty list: the search box takes the keyboard.
  function everything() {
    document.getElementById('tx-search')?.focus({ preventScroll: true });
    host.setView(EVERYTHING);
  }
  function done() {
    selecting = false;
    checked.clear();
  }
  function open(row: MoneyRow) {
    if (selecting) return void check(row, !checked.has(row.id));
    if (wide) return select(row);
    host.open(row.id, { keys: () => shown.map((r) => r.id) });
  }
  async function change(row: MoneyRow, anchor: HTMLElement) {
    const full = (await host.query('transaction', { id: row.id })) as MoneyTransaction;
    const payee = full.payee;
    host.panel(
      {
        kind: 'menu',
        label: `Category for ${row.face.name}`,
        width: 376,
        component: Picker,
        props: {
          title: `Category for ${row.face.name}`,
          current: row.category,
          ids: [row.id],
          payee: payee && { id: payee.face.id, name: payee.face.name, payments: payee.payments },
        },
      },
      anchor,
    );
  }
  function categorise(anchor: HTMLElement) {
    const title = `Category for ${plural(movable.length, 'payment')}`;
    const ids = movable.map((r) => r.id);
    // Once given, the ticking is over.
    const props = { title, ids, after: done };
    host.panel({ kind: 'menu', label: title, width: 376, component: Picker, props }, anchor);
  }

  // The user has scrolled, pressed or typed since: the list is then left where it is.
  let left = false;
  const leave = () => (left = true);
  /** The page asked for last on the way to what is sought. */
  let paged: string | null = null;

  const dayOf = (id: string) => list?.days.find((day) => day.rows.some((r) => r.id === id));
  function go(to: Other, keys = false) {
    if (!dayOf(to.id)) {
      const account = to.card && data.overview?.accounts.find((a) => a.name === to.card)?.id;
      host.setView({ ...EVERYTHING, tmonth: to.date.slice(0, 7), ...(account && { account }) });
    }
    left = false;
    paged = null;
    host.setDraft(SELECTED, to.id);
    sought = { ...to, keys };
  }

  // Once its row is there it is brought into view: after its list is read, and its page.
  $effect(() => {
    const to = sought;
    if (!to) return;
    if (host.draft(SELECTED) !== to.id || (stale && host.off)) return void (sought = null);
    if (stale || !list) return;
    const day = dayOf(to.id);
    if (!day) {
      const after = list.next;
      // Days come whole, newest first: a day already passed is not on a later page.
      if (!after || to.date >= after) sought = null;
      else if (paged !== after) {
        paged = after;
        untrack(() => host.showMore());
      }
      return;
    }
    // Folded among the small payments of its day.
    if (!shown.some((r) => r.id === to.id)) return void untrack(() => unfold(day.date));
    sought = null;
    if (left) return;
    void tick().then(() => {
      const row = section?.querySelector(`[data-key="money:${to.id}"]`);
      if (to.keys) row?.querySelector<HTMLElement>('.hit')?.focus({ preventScroll: true });
      row?.scrollIntoView?.({ block: 'center' });
    });
  });

  function keys(e: KeyboardEvent) {
    const key = (e.target as HTMLElement).closest<HTMLElement>('.tx-row')?.dataset.key;
    const row = key ? shown.find((r) => `money:${r.id}` === key) : undefined;
    if (e.key === 'x' && row && !e.metaKey && !e.ctrlKey) {
      e.preventDefault();
      check(row, !checked.has(row.id));
    } else if (e.key === 'c' && row && !host.off && (row.way === 'out' || row.way === 'refund') && !e.metaKey && !e.ctrlKey) {
      e.preventDefault();
      void change(row, e.target as HTMLElement);
    } else if (e.key === 'Enter' && row && wide && (e.target as HTMLElement).matches('.hit')) {
      e.preventDefault();
      select(row);
      pane?.querySelector<HTMLElement>('button')?.focus();
    } else if (e.key === 'Escape' && (checked.size || selecting)) {
      e.preventDefault();
      done();
    }
  }

  /** The chip of a day: what the one account listed closed with, or for all of them Net balance. */
  function closed({ balance, net }: MoneyDay) {
    if (balance) return { word: balance.owed ? 'Owed' : 'Balance', figure: balanceSaid(balance) };
    if (!net || net.amount === null) return null;
    const word = net.incomplete ? 'Net balance, incomplete' : 'Net balance';
    return { word, figure: rupees(net.amount) };
  }
</script>

<svelte:window onwheel={leave} ontouchstart={leave} onpointerdown={leave} onkeydown={leave} />

{#snippet rows(list: MoneyRow[])}
  {#each list as row (row.id)}
    <Row {row} {categories} selected={wide && row.id === selected} current={row.id === selected} checked={checked.has(row.id)} box={!touch || selecting} off={host.off} {open} {select} {check} {change} />
  {/each}
{/snippet}

<div class="tx-split" class:wide class:selecting class:picking={selecting || picked.length > 0}>
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <section class="tx-listpane surface" aria-label="Transactions" onkeydown={keys} bind:this={section}>
    <div class="ltop">
      <div class="tx-search">
        <Icon name="search" />
        <input
          class="field"
          type="search"
          id="tx-search"
          aria-label="Search all transactions"
          placeholder={host.phone ? 'Search' : 'Search payees, notes and printed text'}
          autocomplete="off"
          value={view.search ?? ''}
          oninput={(e) => host.setView({ search: e.currentTarget.value || undefined })}
        />
        {#if view.search}
          <button type="button" class="tx-x" aria-label="Clear search" onclick={() => host.setView({ search: undefined })}><Icon name="close" /></button>
        {/if}
      </div>
      <Filters {host} {view} />
    </div>
    <div class="lscroll" aria-busy={(!!list && stale && !host.off) || undefined} inert={!!list && stale && !host.off}>
      {#if !list}
        <p class="quiet" role="status">{host.off ? 'That is not in the saved copy.' : 'Reading your transactions'}</p>
      {:else if stale && host.off}
        <p class="quiet" role="status">That is not in the saved copy.</p>
      {:else}
        <div class="countline">
          <p class="count" aria-live="polite">
            {plural(list.count, 'payment')}{apart ? ` · ${apart}` : list.out ? ` · ${rupees(list.out)} out` : ''}{list.moneyIn ? ` · ${rupees(list.moneyIn)} in` : ''}{shared ? ' · no daily balance, as cards share this bill' : ''}
          </p>
          {#if touch && !selecting && list.days.length}
            <button type="button" class="link" onclick={() => (selecting = true)}>Select</button>
          {/if}
        </div>
        {#if !list.days.length}
          <div class="tx-none">
            {#if none}
              <b>{none} has no payments</b>
              <p class="sub">None of its statements lists one.</p>
            {:else}
              <b>Nothing matches</b>
              <p class="sub">{view.search ? 'Try a shorter word, a payee or an amount.' : 'Try another month or remove a filter.'}</p>
            {/if}
            <button type="button" class="btn" onclick={everything}>Show everything</button>
          </div>
        {/if}
        {#each list.days as day (day.date)}
          {@const chip = closed(day)}
          {#if chip}
            <!-- What the day closed with, apart from what moved in it. -->
            <h3 class="tx-day tx-withbal">
              <span class="tx-dleft">
                <span>{dayName(day.date, years)}</span>
                {#if day.out > 0}<small>{rupees(day.out)} out</small>{:else if day.out < 0}<small class="in">+{rupees(-day.out)} in</small>{:else if day.moneyIn}<small class="in">+{rupees(day.moneyIn)} in</small>{/if}
              </span>
              <span class="tx-dbal"><small>{chip.word}</small> <b>{chip.figure}</b></span>
            </h3>
          {:else}
            <h3 class="tx-day">
              <span>{dayName(day.date, years)}</span>
              {#if day.out > 0}<span>{rupees(day.out)}</span>{:else if day.out < 0}<span class="in">+{rupees(-day.out)}</span>{:else if day.moneyIn}<span class="in">+{rupees(day.moneyIn)}</span>{/if}
            </h3>
          {/if}
          <div class="list">
            {#each entries(day) as entry ('row' in entry ? entry.row.id : 'fold')}
              {#if 'row' in entry}
                {@render rows([entry.row])}
              {:else}
                <div class="tx-foldbox">
                  <button type="button" class="tx-fold" aria-expanded={unfolded(day.date)} onclick={() => unfold(day.date)}>
                    <span class="faces" aria-hidden="true">
                      {#each entry.fold.slice(0, 3) as r (r.id)}<Face face={r.face} {categories} category={r.category} size="s" />{/each}
                    </span>
                    <span class="grow"><b>{entry.fold.length} small payments</b></span>
                    <span class="chev"><Icon name={unfolded(day.date) ? 'up' : 'down'} /></span>
                    <span class="tx-amt">{rupees(entry.fold.reduce((sum, r) => sum + r.amount, 0))}</span>
                  </button>
                  {#if unfolded(day.date)}<div class="inner">{@render rows(entry.fold)}</div>{/if}
                </div>
              {/if}
            {/each}
          </div>
        {/each}
        {#if next}
          <div class="more" {@attach nearEnd(next)}><button type="button" class="btn" disabled={host.off} onclick={() => host.showMore()}>Show more</button></div>
        {/if}
      {/if}
    </div>
    {#if selecting || picked.length}
      <div class="tx-selbar" role="toolbar" aria-label="Selected payments">
        <span class="n">
          <b>{picked.length} selected</b>
          <small>{[total('out') ? `${rupees(total('out'))} out` : '', total('in') ? `${rupees(total('in'))} in` : ''].filter(Boolean).join(' · ')}</small>
        </span>
        <button type="button" class="btn primary" disabled={host.off || !movable.length} onclick={(e) => categorise(e.currentTarget)}>Category</button>
        <button type="button" class="btn" onclick={done}>Done</button>
      </div>
    {/if}
  </section>
  {#if wide}
    <section class="tx-pane surface" aria-label="Selected payment" bind:this={pane}>
      {#if t}
        {#key t.row.id}<Detail {t} {host} {go} all={(id, name) => showPayee(host, id, name)} />{/key}
      {:else}
        <p class="sub tx-nodetail">{detail.failed ? 'That is not in the saved copy.' : selected ? 'Reading' : 'No payment selected.'}</p>
      {/if}
    </section>
  {/if}
</div>
