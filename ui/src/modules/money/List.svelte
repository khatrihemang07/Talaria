<!-- Every transaction, by day and without a break, with the one opened beside it. In
     Transactions, and on an account's own page. -->
<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { SvelteSet } from 'svelte/reactivity';
  import Icon from '../../lib/design/Icon.svelte';
  import { byFinger } from './touch';
  import type { ScreenHost } from '../../lib/modules/types';
  import { listKey, type MoneyData } from './adapter';
  import Detail from './Detail.svelte';
  import Face from './Face.svelte';
  import Filters from './Filters.svelte';
  import Est from './Est.svelte';
  import { approx, dayName, plural, rupees } from './format';
  import { useApp } from '../../shell/store.svelte';
  import { INTO_LIST, LIST_BACK, type ListBack, openAccount, type Other, SELECTED, showPayee } from './go';
  import MonthBar from './MonthBar.svelte';
  import Picker from './Picker.svelte';
  import { reading } from './reading.svelte';
  import Row from './Row.svelte';
  import type { MoneyDay, MoneyList, MoneyRow, MoneyTransaction } from './types';
  import { EVERYTHING, listInput, type View } from './view';

  let { host, view, wide }: { host: ScreenHost; view: View; wide: boolean } = $props();
  const app = useApp();
  /** A finger has no hover, so ticking is a mode there: by the pointer, never by the width. */
  const touch = $derived(byFinger(app.device.platform));
  let selecting = $state(false);
  const data = $derived(host.data<MoneyData>());
  const categories = $derived(data.overview?.categories ?? []);
  const list = $derived(data.list);
  const stale = $derived(data.asked !== listKey(view));
  /** On an account's page the list is a box of its own, of a fitting height. */
  const inpage = $derived(view.place === 'accounts' && !host.phone);
  /** It scrolls by itself; else it is part of a page that does. */
  const own = $derived(!host.phone && (wide || inpage));
  /** The one account or group listed, where anything is. */
  const account = $derived(listInput(view).account);
  const alone = $derived(
    view.place === 'accounts' && !data.overview?.groups?.some((g) => g.id === view.open),
  );

  // Nothing listed for an account may be because it has nothing at all, which is asked.
  const empty = $derived(
    account && !view.category && !view.direction && !view.payee && !view.search && !view.tfrom && !view.tto && list && !list.days.length
      ? account
      : null,
  );
  const ever = reading<MoneyList>(
    () => empty,
    () => host.data(),
    (id) => host.query('transactions', { account: id }),
  );
  const none = $derived(
    empty && ever.value?.count === 0
      ? [...(data.overview?.accounts ?? []), ...(data.overview?.groups ?? [])].find((a) => a.id === empty)?.name
      : undefined,
  );

  // Pressed into from elsewhere: the keyboard goes to the chosen row, or the first.
  let section = $state<HTMLElement>();
  $effect(() => {
    if (!host.draft(INTO_LIST) || !list || stale || host.covered) return;
    // Back from a payment: its row takes the keyboard once the list is where it was.
    const back = untrack(() => host.draft(LIST_BACK));
    if (back && (JSON.parse(back) as ListBack).row) {
      untrack(() => host.setDraft(INTO_LIST, undefined));
      return;
    }
    // A payment pressed elsewhere may be pages below the first of its month.
    const wanted = host.draft(SELECTED);
    if (wanted && (view.at || list.days.some((d) => d.rows.some((r) => r.id === wanted)))) {
      untrack(() => {
        host.setDraft(INTO_LIST, undefined);
        left = false;
        paged = null;
        const date = view.at ? `${view.at}-01` : list.days.at(-1)!.date;
        sought = { id: wanted, date, keys: true };
      });
      return;
    }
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
  /** A payment pressed in the panel, awaited in the list, and whether by the keyboard. */
  let sought = $state.raw<(Other & { keys: boolean }) | null>(null);
  /** The payment open in the panel. Nothing is until a row is pressed. */
  const opened = $derived.by(() => {
    const wanted = wide ? host.draft(SELECTED) : undefined;
    return wanted && (wanted === sought?.id || shown.some((r) => r.id === wanted)) ? wanted : null;
  });
  /** Where the keyboard was last among the rows. */
  let cursor = $state<string>();
  const current = $derived(
    [cursor, opened].find((id) => shown.some((r) => r.id === id)) ??
      (shown.find((r) => r.way === 'out') ?? shown[0])?.id,
  );

  /** The room the list is given: with little of it, a row stacks what it says. */
  let room = $state(0);
  const slim = $derived(host.phone || !!opened || (room > 0 && room < 820));

  const detail = reading<MoneyTransaction>(
    () => opened,
    () => host.data(),
    (id) => host.query('transaction', { id }),
  );
  // The last one stays while the next is read, so the panel never blinks.
  let kept = $state.raw<MoneyTransaction>();
  $effect(() => {
    if (!opened) kept = undefined;
    else if (detail.value) kept = detail.value;
  });
  const t = $derived(opened && kept && (detail.value ?? (shown.some((r) => r.id === kept!.row.id) ? kept : undefined)));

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

  let lscroll = $state<HTMLElement>();
  let bar = $state<HTMLElement>();
  let barHeight = $state(0);
  const scroller = () => (own ? lscroll : document.getElementById('scroll'));
  const rowOf = (id: string) => section?.querySelector<HTMLElement>(`[data-key="money:${id}"]`);
  const blockOf = (date: string) => lscroll?.querySelector<HTMLElement>(`[data-day^="${date}"]`);

  /** A phone's page scrolls under a bar of its own, which the month stands below. */
  let under = $state(0);
  $effect(() => {
    const over = host.phone ? document.querySelector<HTMLElement>('.topbar') : null;
    under = over?.offsetHeight ?? 0;
    if (!over || typeof ResizeObserver === 'undefined') return;
    const watch = new ResizeObserver(() => (under = over.offsetHeight));
    watch.observe(over);
    return () => watch.disconnect();
  });

  /** The next page is asked for as the end comes near, newer days as the top does. */
  const next = $derived(list?.next ?? null);
  const prev = $derived(list?.prev ?? null);
  const near = (page: string | null, ask: () => void) => (node: Element) => {
    if (!page || typeof IntersectionObserver === 'undefined') return;
    let asked = false;
    const watch = new IntersectionObserver(
      (seen) => {
        if (asked || host.off || !seen.some((s) => s.isIntersecting)) return;
        asked = true;
        ask();
      },
      { root: own ? lscroll : null, rootMargin: '600px' },
    );
    watch.observe(node);
    return () => watch.disconnect();
  };
  const newer = () => host.setView({ up: (view.up ?? 0) + 1 }, { keepPages: true });

  /** The topmost day in view, found among the days' boxes in a few steps. */
  let topDay = $state<string>();
  function look() {
    const box = scroller();
    const blocks = lscroll?.querySelectorAll<HTMLElement>('[data-day]');
    if (!box?.scrollTop || !blocks?.length) return void (topDay = undefined);
    const line = Math.max(box.getBoundingClientRect().top, bar?.getBoundingClientRect().bottom ?? 0) + 1;
    let low = 0;
    let high = blocks.length - 1;
    while (low < high) {
      const mid = (low + high) >> 1;
      if (blocks[mid]!.getBoundingClientRect().bottom > line) high = mid;
      else low = mid + 1;
    }
    topDay = blocks[low]!.dataset.day;
  }
  $effect(() => {
    const box = own ? lscroll : document.getElementById('scroll');
    if (!box) return;
    let frame = 0;
    const scrolled = () => {
      frame ||= requestAnimationFrame(() => {
        frame = 0;
        look();
      });
    };
    box.addEventListener('scroll', scrolled, { passive: true });
    return () => {
      box.removeEventListener('scroll', scrolled);
      cancelAnimationFrame(frame);
    };
  });
  const month = $derived(
    (list?.days.find((d) => d.date === topDay) ?? list?.days[0])?.date.slice(0, 7),
  );

  /** A month asked for and not yet listed: the page goes to its start once it is. */
  let jumped = false;
  /** Brings a day to the head of what shows: on a phone under the bars that stay, and by the
      page's own scroll alone, which `scrollIntoView` would not keep to. */
  function toHead(day: HTMLElement) {
    const box = scroller();
    if (!box) return;
    const bars = own ? 0 : under + (bar?.offsetHeight ?? 0);
    box.scrollTop += day.getBoundingClientRect().top - box.getBoundingClientRect().top - bars;
  }
  function showMonth(to: string) {
    const first = list!.days.find((d) => d.date.startsWith(to));
    const newest = to === list!.months[0]?.month;
    if (newest && view.at) host.setView({ at: undefined, up: undefined });
    // Its newest day is here where something newer is, or nothing newer is left out.
    else if (first && (first !== list!.days[0] || !prev || (view.at === to && !view.up))) {
      topDay = first.date;
      const day = blockOf(first.date);
      if (day) toHead(day);
      return;
    } else host.setView({ at: to, up: undefined });
    jumped = true;
  }

  // Another list starts at its top. Newer days put above must not move what is in view.
  let listed: string | undefined;
  let monthOfList: string | undefined;
  let anchor: { date: string; top: number } | null = null;
  $effect.pre(() => {
    void list;
    untrack(() => {
      const first = lscroll?.querySelector<HTMLElement>('[data-day]');
      anchor = first ? { date: first.dataset.day!, top: first.getBoundingClientRect().top } : null;
    });
  });
  $effect(() => {
    const asked = data.asked;
    const days = list?.days;
    untrack(() => {
      const box = scroller();
      if (asked !== listed) {
        // A month asked for from outside, such as by a chart on the page.
        const came = listed !== undefined && view.at !== monthOfList;
        listed = asked;
        monthOfList = view.at;
        topDay = undefined;
        // A month jumped to starts at its first day, with the way to newer days above it: that
        // day then stays put as they come.
        const first = view.at ? blockOf(view.at) : jumped ? lscroll?.querySelector<HTMLElement>('[data-day]') : null;
        if (own && lscroll) lscroll.scrollTop = 0;
        if (first && (own || jumped || came)) toHead(first);
        jumped = false;
        return;
      }
      const was = anchor && blockOf(anchor.date);
      if (box && was && days?.[0] && days[0].date > anchor!.date)
        box.scrollTop += was.getBoundingClientRect().top - anchor!.top;
    });
  });

  /* Back to the list as it was left: read on to the day that was at its head and the payment
     left from, put the day where it stood, and give the payment the keyboard. */
  let readTo: string | null = null;
  $effect(() => {
    const kept = host.draft(LIST_BACK);
    if (!kept || !list || stale || !lscroll) return;
    const { day, offset = 0, to, row } = JSON.parse(kept) as ListBack;
    const oldest = [day, to, row?.date].filter((d) => d !== undefined).sort()[0];
    if (!left && oldest && !blockOf(oldest) && list.next && oldest < list.next) {
      if (readTo !== list.next) {
        readTo = list.next;
        untrack(() => host.showMore());
      }
      return;
    }
    if (row) cursor = row.id;
    // After the list has set itself for what it now holds.
    void tick().then(() => {
      host.setDraft(LIST_BACK, undefined);
      const box = scroller();
      if (left || !box) return;
      const block = day ? blockOf(day) : null;
      if (block)
        box.scrollTop +=
          block.getBoundingClientRect().top - box.getBoundingClientRect().top - offset;
      if (row) rowOf(row.id)?.querySelector<HTMLElement>('.hit')?.focus({ preventScroll: true });
    });
  });

  /** The rows and the head change height as the panel comes and goes: this row stays where it
      is, unless that would leave some of it out of sight. */
  async function hold(id: string, change: () => void) {
    const was = rowOf(id)?.getBoundingClientRect().top;
    change();
    await tick();
    const box = scroller();
    const row = rowOf(id);
    if (!box || was === undefined || !row) return;
    const { top: now, height } = row.getBoundingClientRect();
    const shows = box.getBoundingClientRect();
    // The day's name stands over the head of the list.
    const over = row.closest('[data-day]')?.querySelector('.tx-day')?.getBoundingClientRect().height;
    const to = Math.max(shows.top + (over ?? 0), Math.min(was, shows.bottom - height));
    if (own && now !== to) box.scrollTop += now - to;
  }
  async function close() {
    const id = opened;
    if (!id) return;
    await hold(id, () => host.setDraft(SELECTED, undefined));
    rowOf(id)?.querySelector<HTMLElement>('.hit')?.focus({ preventScroll: true });
  }
  // Back closes the panel.
  const paneled = $derived(!!opened);
  $effect(() => {
    if (paneled) return untrack(() => host.wayBack(() => void close()));
  });

  /** A press focuses the row before it counts, which must not open it. */
  let pointed = false;
  /** With the panel open, it follows the keyboard. */
  function focused(row: MoneyRow) {
    cursor = row.id;
    entering = false;
    if (!pointed && opened && opened !== row.id) host.setDraft(SELECTED, row.id);
  }
  // The button goes with the empty list: the search box takes the keyboard.
  function everything() {
    document.getElementById('tx-search')?.focus({ preventScroll: true });
    host.setView(EVERYTHING);
  }
  function done() {
    selecting = false;
    checked.clear();
  }
  /** Opened by the keyboard, which goes into the panel once it says who. */
  let entering = $state(false);
  let pane = $state<HTMLElement>();
  $effect(() => {
    if (!entering || !t || t.row.id !== opened) return;
    entering = false;
    void tick().then(() => pane?.querySelector<HTMLElement>('button, textarea')?.focus());
  });
  function open(row: MoneyRow, keys: boolean) {
    if (selecting) return void check(row, !checked.has(row.id));
    if (!wide) return host.open(row.id, { keys: () => shown.map((r) => r.id) });
    entering = keys;
    if (opened === row.id) return void (keys || close());
    cursor = row.id;
    void hold(row.id, () => host.setDraft(SELECTED, row.id));
  }
  async function change(row: MoneyRow, anchor: HTMLElement) {
    const full = (await host.query('transaction', { id: row.id })) as MoneyTransaction;
    const payee = full.payee;
    host.panel(
      {
        kind: 'menu',
        label: `Category for ${row.face.name}`,
        width: 484,
        component: Picker,
        props: {
          title: `Category for ${row.face.name}`,
          current: row.category,
          ids: [row.id],
          guessed: row.guessed,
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
    host.panel({ kind: 'menu', label: title, width: 484, component: Picker, props }, anchor);
  }

  // The user has scrolled, pressed or typed since: the list is then left where it is.
  let left = false;
  const leave = () => (left = true);
  /** The page asked for last on the way to what is sought. */
  let paged: string | null = null;

  const dayOf = (id: string) => list?.days.find((day) => day.rows.some((r) => r.id === id));
  function go(to: Other, keys = false) {
    if (!dayOf(to.id)) {
      const at = to.date.slice(0, 7);
      // A card's side is listed only in the card's own list.
      if (to.card && view.place === 'accounts' && to.card !== view.open) {
        openAccount(host, to.card);
        host.setView({ at });
      } else {
        const card = to.card && view.place !== 'accounts' ? { account: to.card } : {};
        host.setView({ ...EVERYTHING, at, ...card });
      }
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
      const row = rowOf(to.id);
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
    } else if (e.key === 'Escape' && (checked.size || selecting)) {
      e.preventDefault();
      done();
    } else escape(e);
  }
  /** Escape clears the search, then leaves the box, before it means anything else. */
  function searchKeys(e: KeyboardEvent & { currentTarget: HTMLInputElement }) {
    if (e.key !== 'Escape') return;
    e.preventDefault();
    e.stopPropagation();
    if (view.search) host.setView({ search: undefined, at: undefined, up: undefined });
    else e.currentTarget.blur();
  }
  function paneKeys(e: KeyboardEvent) {
    // An arrow from the panel goes back to its row, from where the arrows move as ever.
    if (/^Arrow(Up|Down)$/.test(e.key) && !(e.target as Element).matches('input, textarea')) {
      e.preventDefault();
      rowOf(opened!)?.querySelector<HTMLElement>('.hit')?.focus();
    } else escape(e);
  }
  function escape(e: KeyboardEvent) {
    if (e.key !== 'Escape' || e.defaultPrevented || !opened) return;
    e.preventDefault();
    void close();
  }
</script>

<svelte:window
  onwheel={leave}
  ontouchstart={leave}
  onpointerdowncapture={() => ((pointed = true), leave())}
  onkeydowncapture={() => ((pointed = false), leave())}
/>

{#snippet rows(list: MoneyRow[])}
  {#each list as row (row.id)}
    <Row {row} {categories} {slim} {alone} selected={row.id === opened} current={row.id === current} checked={checked.has(row.id)} box={!touch || selecting} off={host.off} {open} {focused} {check} {change} />
  {/each}
{/snippet}

{#snippet heading(day: MoneyDay)}
  <h3 class="tx-day">
    <span class="tx-dleft">
      <span>{dayName(day.date)}</span>
      {#if day.out > 0}<small>{rupees(day.out)} out</small>{:else if day.out < 0}<small class="in">+{rupees(-day.out)} in</small>{:else if day.moneyIn}<small class="in">+{rupees(day.moneyIn)} in</small>{/if}
    </span>
    <!-- With a bank not known it would not be Net balance: the panel says what there is. -->
    {#if day.net && day.net.amount !== null && !day.net.incomplete}
      <span class="tx-dnet">Net balance <Est said={approx(rupees(day.net.amount), day.net.estimated)} /></span>
    {/if}
  </h3>
{/snippet}

<div class="tx-split listed" class:wide class:inpage class:own class:paneled class:selecting class:picking={selecting || picked.length > 0}>
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <section class="tx-listpane surface" aria-label="Transactions" onkeydown={keys} bind:this={section} bind:clientWidth={room} style:--barh="{barHeight}px" style:--under="{under}px">
    <div class="ltop">
      <div class="tx-search">
        <Icon name="search" />
        <input
          class="field"
          type="search"
          id="tx-search"
          aria-label="Search all transactions"
          placeholder={host.phone || opened ? 'Search' : 'Search payees, notes and printed text'}
          autocomplete="off"
          value={view.search ?? ''}
          oninput={(e) => host.setView({ search: e.currentTarget.value || undefined, at: undefined, up: undefined })}
          onkeydown={searchKeys}
        />
        {#if view.search}
          <button type="button" class="tx-x" aria-label="Clear search" onclick={() => host.setView({ search: undefined, at: undefined, up: undefined })}><Icon name="close" /></button>
        {/if}
      </div>
      <Filters {host} {view} />
    </div>
    {#if list && month && list.months.length && !(stale && host.off)}
      <div class="tx-monthbar" bind:this={bar} bind:clientHeight={barHeight}>
        <MonthBar {host} months={list.months} {month} choose={showMonth} select={touch && !selecting ? () => (selecting = true) : null} />
      </div>
    {/if}
    <div class="lscroll" data-own={own || undefined} bind:this={lscroll} aria-busy={(!!list && stale && !host.off) || undefined} inert={!!list && stale && !host.off}>
      {#if !list}
        <p class="quiet" role="status">{host.off ? 'That is not in the saved copy.' : 'Reading your transactions'}</p>
      {:else if stale && host.off}
        <p class="quiet" role="status">That is not in the saved copy.</p>
      {:else}
        <p class="sr" aria-live="polite">{plural(list.count, 'payment')}</p>
        {#if !list.days.length}
          <div class="tx-none">
            {#if none}
              <b>{none} has no payments</b>
              <p class="sub">None of its statements lists one.</p>
            {:else}
              <b>Nothing matches</b>
              <p class="sub">{view.search ? 'Try a shorter word, a payee or an amount.' : 'Try other days or remove a filter.'}</p>
            {/if}
            <button type="button" class="btn" onclick={everything}>Show everything</button>
          </div>
        {/if}
        {#if prev}
          <div class="more" {@attach near(prev, newer)}><button type="button" class="btn" disabled={host.off} onclick={newer}>Show newer</button></div>
        {/if}
        {#each list.days as day (day.date)}
          <div class="tx-dayblock" data-day={day.date}>
            {@render heading(day)}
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
          </div>
        {/each}
        {#if next}
          <div class="more" {@attach near(next, () => host.showMore())}><button type="button" class="btn" disabled={host.off} onclick={() => host.showMore()}>Show more</button></div>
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
  {#if opened}
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <section class="tx-pane surface" aria-label="Selected payment" onkeydown={paneKeys} bind:this={pane}>
      {#if t}
        {#key t.row.id}<Detail {t} {host} {go} all={(id, name) => showPayee(host, id, name)} close={() => void close()} />{/key}
      {:else}
        <p class="sub tx-nodetail">{detail.failed ? 'That is not in the saved copy.' : 'Reading'}</p>
      {/if}
    </section>
  {/if}
</div>
