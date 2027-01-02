<!--
  Every person and shop nobody has placed, the most paid first, each placed with one press and
  taken back in the same row. It can be left at any time.
-->
<script lang="ts">
  import { tick, untrack } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import Segmented from '../../lib/design/Segmented.svelte';
  import type { PanelHost } from '../../lib/modules/types';
  import type { MoneyData } from './adapter';
  import Face from './Face.svelte';
  import { dayBrief, plural, rupees } from './format';
  import { lookOf } from './looks';
  import { reading } from './reading.svelte';
  import Tree from './Tree.svelte';
  import type { MoneyWho, MoneyWhoName } from './types';

  let { host }: { host: PanelHost } = $props();
  const data = $derived(host.data<MoneyData>());
  const categories = $derived(data.overview?.categories ?? []);
  const who = reading<MoneyWho>(
    () => 'who',
    () => host.data(),
    () => host.query('who', null),
  );

  /** So many rows are drawn at a time: there may be a thousand. */
  const STEP = 40;
  /** So many of the most used are offered on a row. */
  const QUICK = 3;
  const KINDS = [
    { value: 'all', label: 'All' },
    { value: 'shop', label: 'Shops' },
    { value: 'person', label: 'People' },
  ];
  let kind = $state('all');
  let query = $state('');
  let limit = $state(STEP);
  let list = $state<HTMLElement>();
  function narrowed() {
    limit = STEP;
    placed = {};
    if (list) list.scrollTop = 0;
  }

  /** What was placed here, which stays in its row until the list is narrowed anew. */
  let placed = $state<Record<string, { name: MoneyWhoName; category: string; undo?: () => void }>>(
    {},
  );
  const names = $derived(who.value?.names ?? []);
  const left = $derived(names.filter((n) => !placed[n.face.id!]).length);
  const rows = $derived(
    [
      ...names.filter((n) => !placed[n.face.id!]),
      ...Object.values(placed).map((p) => p.name),
    ].sort((a, b) => b.total - a.total || a.face.name.localeCompare(b.face.name)),
  );
  const matching = $derived.by(() => {
    const wanted = query.trim().toLowerCase();
    return rows.filter(
      (n) =>
        (kind === 'all' || n.face.kind === kind) &&
        (!wanted || n.face.name.toLowerCase().includes(wanted)),
    );
  });
  function more() {
    limit += STEP;
  }
  function scrolled(e: Event) {
    const at = e.currentTarget as HTMLElement;
    if (limit < matching.length && at.scrollHeight - at.scrollTop - at.clientHeight < 600) more();
  }

  // The most used as they were when this opened, so that no chip moves under the pointer.
  const used = untrack(() => host.data<MoneyData>().overview?.used);
  const quick = $derived.by(() => {
    const of = (ids: string[] = []) =>
      [...new Set([...ids, ...(used?.all ?? [])])]
        .flatMap((id) => categories.filter((c) => c.id === id && c.id !== 'unsorted'))
        .slice(0, QUICK);
    return { person: of(used?.people), shop: of(used?.shops), bank: of(used?.all) };
  });
  const guessing = $derived(data.overview?.guessing);
  /** What a row offers: a guess to keep or AI's suggestion first, and then the most used. */
  const offered = (name: MoneyWhoName) => {
    const first = categories.find((c) => c.id === (name.guess ?? name.suggested));
    if (!first) return quick[name.face.kind];
    return [first, ...quick[name.face.kind].filter((c) => c.id !== first.id)].slice(0, QUICK);
  };
  const said = (id: string) => {
    const c = categories.find((c) => c.id === id);
    const above = categories.find((t) => t.id === c?.parent);
    return above ? `${above.name}, ${c!.name}` : (c?.name ?? '');
  };

  const row = (id: string, selector: string) =>
    list?.querySelector<HTMLElement>(`[data-payee="${CSS.escape(id)}"] ${selector}`);
  /** A double press must not place what has moved under it. */
  let last = 0;
  async function place(name: MoneyWhoName, category: string) {
    const id = name.face.id!;
    if (Date.now() - last < 400) return;
    last = Date.now();
    placed[id] = { name, category };
    const back = () => {
      delete placed[id];
      void tick().then(() => row(id, '.tx-cat')?.focus({ preventScroll: true }));
    };
    let undo: (() => void) | undefined;
    const done = await host.act('place', { id, category }, back, (take) => (undo = take));
    if (!done) return void delete placed[id];
    if (placed[id]) placed[id].undo = undo;
    await tick();
    row(id, '.link')?.focus({ preventScroll: true });
  }

  /** The payee whose category is chosen from all of them. */
  let picking = $state<MoneyWhoName | null>(null);
  let over = $state<HTMLElement>();
  async function pick(name: MoneyWhoName) {
    picking = name;
    await tick();
    over?.querySelector<HTMLElement>('[data-first]')?.focus({ preventScroll: true });
  }
  async function unpick() {
    const id = picking?.face.id;
    picking = null;
    await tick();
    if (id) row(id, '.tx-more')?.focus({ preventScroll: true });
  }
  $effect(() => {
    host.backStep(
      picking
        ? () => {
            void unpick();
            return true;
          }
        : null,
    );
    return () => host.backStep(null);
  });
  function overKeys(e: KeyboardEvent) {
    if (e.key !== 'Escape') return;
    e.preventDefault();
    e.stopPropagation();
    void unpick();
  }
</script>

<header class="mh" inert={!!picking}>
  <b>Sort payees</b>
  <span class="pos" aria-live="polite">{who.value ? `${left} left` : ''}</span>
  <button type="button" class="ibtn" aria-label="Close" onclick={() => host.close()}><Icon name="close" /></button>
</header>
<div class="tx-sort" inert={!!picking}>
  <div class="tx-stools">
    <Segmented label="Which payees" options={KINDS} value={kind} onchange={(v) => { kind = v; narrowed(); }} />
    <label class="tx-search">
      <Icon name="search" />
      <input class="field" type="search" aria-label="Search payees" placeholder="Search payees" autocomplete="off" data-first={!host.phone || undefined} bind:value={query} oninput={narrowed} />
    </label>
  </div>
  {#if host.offReason}
    <p class="sub off" role="status">{host.offReason}</p>
  {:else if guessing?.asking}
    <p class="sub off" role="status">AI is guessing what some shops sell.</p>
  {:else if guessing?.trouble}
    <p class="sub off" role="status">AI cannot guess categories now. {guessing.trouble}</p>
  {/if}
  <div class="tx-slist" bind:this={list} onscroll={scrolled}>
    {#if !who.value}
      <p class="quiet" role="status">{who.failed ? 'That is not in the saved copy.' : 'Reading'}</p>
    {:else}
      {#each matching.slice(0, limit) as name (name.face.id)}
        {@const id = name.face.id!}
        {@const done = placed[id]}
        <div class="tx-srow" data-payee={id}>
          <div class="tx-sline">
            <Face face={name.face} {categories} category={done?.category ?? name.guess ?? 'unsorted'} size="s" />
            <span class="who"><b>{name.face.name}</b><small>{plural(name.payments, 'payment')}{name.latest[0] ? `, last ${dayBrief(name.latest[0].date, host.now.date)}` : ''}{name.guess && !done ? " · AI's guess" : ''}</small></span>
            <span class="tx-amt">{rupees(name.total)}</span>
          </div>
          {#if done}
            <div class="tx-placed">
              <Icon name="check" />
              <span role="status">Placed in {said(done.category)}. {name.payments === 1 ? 'Its payment.' : `All ${name.payments} payments.`}</span>
              {#if done.undo}<button type="button" class="link" aria-label="Undo placing {name.face.name}" disabled={host.off} onclick={() => done.undo?.()}>Undo</button>{/if}
            </div>
          {:else}
            <div class="tx-sugg" role="group" aria-label="Place {name.face.name} in">
              {#each offered(name) as c (c.id)}
                {@const keep = c.id === name.guess}
                {@const suggested = c.id === name.suggested}
                <button type="button" class="tx-cat" class:guessed={keep} class:suggested style:--c={lookOf(categories, c.id).colour} disabled={host.off} onclick={() => place(name, c.id)}><i aria-hidden="true"></i><span>{keep ? `Keep ${c.name}` : suggested ? `AI suggests ${c.name}` : c.name}</span></button>
              {/each}
              <button type="button" class="tx-cat tx-more" aria-haspopup="dialog" aria-label="More categories for {name.face.name}" disabled={host.off} onclick={() => pick(name)}><span>More…</span></button>
            </div>
          {/if}
        </div>
      {:else}
        <p class="quiet" role="status">{rows.length ? 'No payee matches.' : 'Everyone is placed. New names show up here as statements come in.'}</p>
      {/each}
      {#if limit < matching.length}
        <button type="button" class="btn tx-showmore" onclick={more}>Show more</button>
      {/if}
    {/if}
  </div>
  <div class="tx-sortfoot">
    <button type="button" class="btn" onclick={() => host.close()}>Done</button>
    <span class="sub">Largest first. Stop any time: what you placed stays.</span>
  </div>
</div>
{#if picking}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="tx-over" bind:this={over} onkeydown={overKeys}>
    <button type="button" class="tx-shade" tabindex="-1" aria-label="Back to the payees" onclick={unpick}></button>
    <div class="tx-overbox" role="dialog" aria-label="Category for {picking.face.name}">
      <Tree title="Category for {picking.face.name}" {host} current={picking.guess} guessed={!!picking.guess} choose={(category) => {
        const name = picking!;
        picking = null;
        last = 0;
        void place(name, category);
      }} />
    </div>
  </div>
{/if}
