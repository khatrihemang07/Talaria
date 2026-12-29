<!-- The rows, grouped: a table with menus on its headings, or one short card a job on a phone. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import ColumnMenu from './ColumnMenu.svelte';
  import ColumnsMenu from './ColumnsMenu.svelte';
  import { acts, type ApplyData } from './adapter';
  import GroupHead from './GroupHead.svelte';
  import JobRow from './JobRow.svelte';
  import { dropPlace, movable, placeFor } from './reorder';
  import type { ApplyRow } from './types';
  import { type ApplyView, COLUMNS_KEY, DEFAULT_VIEW, em, filtered, isFiltered, isFolded, list as listed, PICKED_KEY, shownColumns } from './view';

  let {
    host,
    data,
    view,
    stale,
    cards,
    say,
  }: {
    host: ScreenHost;
    data: ApplyData;
    view: ApplyView;
    /** The rows are the answer to another question than the view asks now. */
    stale: boolean;
    /** One short card a job, where there is no room for the table. */
    cards: boolean;
    say: (words: string) => void;
  } = $props();

  const list = $derived(data.list!);
  const columns = $derived(shownColumns(host.draft(COLUMNS_KEY)));
  /** The last column holds a row's one button, and in the heading, Columns. */
  const ACT = 164;
  const template = $derived(`${columns.map((c) => c.width).join(' ')} ${em(ACT)}`);
  const least = $derived(columns.reduce((n, c) => n + c.least, ACT));
  const picked = $derived(listed(host.draft(PICKED_KEY)));
  const flat = $derived(data.input.group === 'none');
  const groups = $derived(
    list.groups.map((g) => ({
      ...g,
      rows: list.rows.filter((r) => r.group === g.id),
      open: flat || !isFolded(view, g.id),
    })),
  );
  // Asked again as the window steps on into later pages.
  const needs = () =>
    (host.data<ApplyData>().list?.rows ?? []).filter((r) => r.stage === 'needs_you').map((r) => r.id);

  /** Arrows and dragging only while a group shows its own whole order. */
  // A chosen stage or day hides none of it: only what changes a group's own order or members.
  const ordered = $derived(view.group === 'stage' && !view.sort && !view.search && !view.filters.length);
  const peersOf = (row: ApplyRow) =>
    list.rows.filter((r) => r.stage === row.stage && movable(r));

  async function move(row: ApplyRow, to: number, from?: HTMLElement) {
    const peers = peersOf(row);
    const at = peers.findIndex((r) => r.id === row.id);
    if (to === at || to < 0 || to >= peers.length) return;
    const way = from?.dataset.way;
    if (!(await host.act(...spread(acts.reorder(row.id, placeFor(peers, row.id, to)))))) return;
    say(`Moved to position ${to + 1} of ${peers.length}.`);
    // The button may have moved with its row, or run out of places to go.
    const button = (name: string) => document.querySelector<HTMLButtonElement>(`[data-move="${row.id}"][data-way="${name}"]`);
    const again = way && button(way);
    if (again && !again.disabled) again.focus();
    else if (way) button(way === 'up' ? 'down' : 'up')?.focus();
  }
  const spread = (a: { name: string; input: unknown }): [string, unknown] => [a.name, a.input];

  /** A row being dragged, and the row it would land before. */
  let dragging = $state<{ id: string; before: string | null; to: number } | null>(null);
  function drag(row: ApplyRow, event: PointerEvent & { currentTarget: HTMLElement }) {
    event.preventDefault();
    const grip = event.currentTarget;
    grip.setPointerCapture?.(event.pointerId);
    const peers = peersOf(row);
    const others = peers.filter((r) => r.id !== row.id);
    const boxOf = (id: string) => document.querySelector(`[data-row="${id}"]`)?.getBoundingClientRect();
    const scrolled = () => document.getElementById('scroll')?.scrollTop ?? 0;
    // Where the row was when taken up, and how far the page had scrolled.
    const from = boxOf(row.id);
    const start = { y: event.clientY, scroll: scrolled() };
    const move_ = (e: PointerEvent) => {
      if (!from) return;
      const moved = scrolled() - start.scroll;
      const to = dropPlace(
        { top: from.top - moved, bottom: from.bottom - moved },
        e.clientY - start.y + moved,
        others.flatMap((r) => boxOf(r.id) ?? []),
      );
      // Where it already stands shows no landing.
      const at = peers.findIndex((r) => r.id === row.id);
      dragging = { id: row.id, to, before: to === at ? null : (others[to]?.id ?? null) };
      const scroller = document.getElementById('scroll');
      const edge = scroller?.getBoundingClientRect();
      if (scroller && edge) {
        if (e.clientY > edge.bottom - 40) scroller.scrollTop += 12;
        else if (e.clientY < edge.top + 40) scroller.scrollTop -= 12;
      }
    };
    const stop = (e: PointerEvent) => {
      grip.removeEventListener('pointermove', move_);
      grip.removeEventListener('pointerup', stop);
      grip.removeEventListener('pointercancel', stop);
      const got = dragging;
      dragging = null;
      if (e.type === 'pointerup' && got) void move(row, got.to);
    };
    grip.addEventListener('pointermove', move_);
    grip.addEventListener('pointerup', stop);
    grip.addEventListener('pointercancel', stop);
  }

  function orderOf(row: ApplyRow) {
    if (!ordered || !movable(row)) return null;
    const peers = peersOf(row);
    const at = peers.findIndex((r) => r.id === row.id);
    // The last one loaded goes no further down until the row after it is there to name.
    return {
      first: at === 0,
      last: at === peers.length - 1,
      up: (from: HTMLElement) => void move(row, at - 1, from),
      down: (from: HTMLElement) => void move(row, at + 1, from),
      grab: (e: PointerEvent & { currentTarget: HTMLElement }) => drag(row, e),
    };
  }

  const tickable = (row: ApplyRow) => view.group === 'stage' && row.stage === 'ready';
  function tick(id: string) {
    const next = picked.includes(id) ? picked.filter((p) => p !== id) : [...picked, id];
    host.setDraft(PICKED_KEY, next.join('\n') || undefined);
  }
  function fold(id: string, open: boolean) {
    host.setView({ folded: { ...view.folded, [id]: open } }, { keepPages: true });
  }

  let across = $state(0);
  function scrolled(e: Event & { currentTarget: HTMLElement }) {
    across = e.currentTarget.scrollLeft;
  }
  let head = $state<HTMLElement>();
  $effect(() => {
    if (head) head.scrollLeft = across;
  });

  const clear = () => host.setView({ ...DEFAULT_VIEW, group: view.group, week: view.week });
  const noMatch = $derived(list.matched === 0 && !stale);
</script>

{#snippet groupHead(g: (typeof groups)[number])}
  {#if !flat}
    <GroupHead {cards} {host} {data} {view} group={g} rows={g.rows} {picked} open={g.open} onfold={() => fold(g.id, g.open)} />
  {/if}
{/snippet}

{#snippet job(row: ApplyRow)}
  <JobRow
    {host}
    {row}
    {columns}
    {needs}
    {cards}
    priced={view.sort?.by === 'cost'}
    ticked={tickable(row) ? picked.includes(row.id) : null}
    ontick={() => tick(row.id)}
    order={orderOf(row)}
    dragged={dragging?.id === row.id}
    landing={dragging?.before === row.id}
  />
{/snippet}

{#if stale && list.matched === 0}
  {#if !host.off}<p class="quiet" role="status">Reading your jobs</p>{/if}
{:else if noMatch}
  <div class="noresult">
    <h2>No jobs match</h2>
    <p class="sub">Nothing fits the search and filters that are on.</p>
    <button type="button" class="btn" onclick={clear}>Clear filters</button>
  </div>
{:else if cards}
  {#each groups as g (g.id)}
    <section class="pgroup" aria-label={flat ? 'Jobs' : undefined}>
      {@render groupHead(g)}
      {#if g.open && g.rows.length}
        <div class="mlist">
          {#each g.rows as row (row.id)}{@render job(row)}{/each}
        </div>
      {/if}
    </section>
  {/each}
{:else}
  <div class="jobtable" role="table" aria-label="Jobs" style="--cols:{template};--minw:{em(least)}">
    <div class="thead" role="rowgroup" bind:this={head} class:wideleft={across > 2}>
      <div class="tr" role="row">
        {#each columns as c (c.id)}
          {@const sorted = view.sort?.by === c.id ? view.sort : null}
          {@const on = isFiltered(view.filters, c.id)}
          <div class="th c-{c.id}" role="columnheader" aria-sort={sorted ? (sorted.down ? 'descending' : 'ascending') : 'none'}>
            <button type="button" aria-haspopup="dialog" aria-label="{c.label}{sorted ? `, sorted ${c.order[sorted.down ? 1 : 0]}` : ''}{on ? ', filtered' : ''}" onclick={(e) => host.panel({ label: c.label, kind: 'menu', component: ColumnMenu, props: { column: c.id } }, e.currentTarget)}>
              <span>{c.label}</span>
              {#if sorted}<Icon name={sorted.down ? 'down' : 'up'} />{/if}
              {#if on}<span class="fmark"><Icon name="filter" /></span>{/if}
            </button>
          </div>
        {/each}
        <div class="th c-act" role="columnheader">
          <button type="button" aria-haspopup="dialog" onclick={(e) => host.panel({ label: 'Columns', kind: 'menu', component: ColumnsMenu }, e.currentTarget)}><Icon name="plus" /><span>Columns</span></button>
        </div>
      </div>
    </div>
    <div class="tbody" role="rowgroup" onscroll={scrolled}>
      {#each groups as g (g.id)}
        {@render groupHead(g)}
        {#if g.open}
          {#each g.rows as row (row.id)}{@render job(row)}{/each}
        {/if}
      {/each}
    </div>
  </div>
{/if}
