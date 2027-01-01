<!--
  The categories, two levels, to choose one: search, the most used, then every category with its
  subcategories. A category by itself is a choice too.
-->
<script lang="ts">
  import { tick, untrack } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import type { PanelHost } from '../../lib/modules/types';
  import type { MoneyData } from './adapter';
  import { lookOf } from './looks';
  import Tile from './Tile.svelte';
  import type { MoneyCategory } from './types';

  let {
    title,
    current = null,
    choose,
    guessed = false,
    host,
  }: {
    title: string;
    current?: string | null;
    /** `current` is AI's guess, which a line at the top keeps. */
    guessed?: boolean;
    choose: (category: string) => void;
    host: PanelHost;
  } = $props();

  const MOST = 5;
  const data = $derived(host.data<MoneyData>());
  const categories = $derived(data.overview?.categories ?? []);
  // Not sorted can be left, never chosen.
  const shown = $derived(categories.filter((c) => c.id !== 'unsorted' || current === 'unsorted'));
  const tops = $derived(shown.filter((c) => !c.parent));
  const under = (id: string) => shown.filter((c) => c.parent === id);
  // As they were when this opened, so that nothing moves under the pointer.
  const usedIds = untrack(() => data.overview?.used.all ?? []);
  const used = $derived(
    usedIds.flatMap((id) => shown.filter((c) => c.id === id)).slice(0, MOST),
  );

  let query = $state('');
  const wanted = $derived(query.trim().toLowerCase());
  const hits = $derived.by(() => {
    if (!wanted) return [];
    const rank = (c: MoneyCategory) => {
      const at = usedIds.indexOf(c.id);
      return at < 0 ? usedIds.length : at;
    };
    return shown
      .filter((c) => c.name.toLowerCase().includes(wanted))
      .sort((a, b) => rank(a) - rank(b));
  });
  const aboveOf = (c: MoneyCategory) => categories.find((t) => t.id === c.parent);

  let box = $state<HTMLElement>();
  let naming = $state(false);
  let added = $state('');
  /** The category a new one goes into; empty for one of its own. */
  let inside = $state('');
  let wrong = $state('');

  async function focus(selector: string) {
    await tick();
    box?.querySelector<HTMLElement>(selector)?.focus();
  }
  function name(start: string) {
    added = start;
    inside = '';
    wrong = '';
    naming = true;
    void focus('.tx-form input');
  }
  function cancel() {
    naming = false;
    void focus('.tx-search input');
  }
  async function add(event: SubmitEvent) {
    event.preventDefault();
    const called = added.trim();
    wrong = !called
      ? 'Give it a name.'
      : categories.some((c) => c.name.toLowerCase() === called.toLowerCase())
        ? 'There is a category of that name.'
        : '';
    if (wrong) return focus('.tx-form input');
    const above = categories.find((c) => c.id === inside);
    const input = {
      id: crypto.randomUUID(),
      new: true,
      name: called,
      colour: above?.colour ?? 'grey',
      icon: above?.icon ?? 'dots',
      counts: above?.counts ?? true,
      parent: above?.id ?? null,
    };
    if (!(await host.act('category_save', input))) return;
    naming = false;
    choose(input.id);
  }
  function enter(e: KeyboardEvent) {
    if (e.key !== 'Enter' || e.repeat || !wanted) return;
    e.preventDefault();
    if (hits[0]) choose(hits[0].id);
    else name(query.trim());
  }

  const first = $derived(current ?? used[0]?.id ?? tops[0]?.id);
</script>

{#snippet chip(c: MoneyCategory, most: boolean)}
  <button type="button" class="tx-cat" style:--c={lookOf(categories, c.id).colour} aria-pressed={c.id === current} data-first={(!most && host.phone && c.id === first) || undefined} disabled={host.off} onclick={() => choose(c.id)}>
    <i aria-hidden="true"></i><span>{c.name}</span>{#if c.id === current}<Icon name="check" />{/if}
  </button>
{/snippet}

<div class="tx-tree" bind:this={box}>
  {#if naming}
    <h2>New category</h2>
    <form class="tx-form" onsubmit={add}>
      <input class="field" aria-label="New category name" placeholder="Name" maxlength="30" bind:value={added} />
      {#if wrong}<p class="err" role="alert">{wrong}</p>{/if}
      <h3 id="tx-inside">Where</h3>
      <div class="tx-inside" role="group" aria-labelledby="tx-inside">
        <button type="button" class="tx-cat" aria-pressed={inside === ''} onclick={() => (inside = '')}><span>A category of its own</span></button>
        {#each categories.filter((c) => !c.parent && c.id !== 'unsorted') as c (c.id)}
          <button type="button" class="tx-cat" style:--c={lookOf(categories, c.id).colour} aria-pressed={inside === c.id} onclick={() => (inside = c.id)}><i aria-hidden="true"></i><span>In {c.name}</span></button>
        {/each}
      </div>
      <button type="submit" class="btn primary" disabled={host.off}>Add</button>
      <button type="button" class="btn" onclick={cancel}>Cancel</button>
    </form>
  {:else}
    <h2>{title}</h2>
    {#if guessed && current}
      <button type="button" class="btn tx-keep" disabled={host.off} onclick={() => choose(current)}><Icon name="check" />Keep {lookOf(categories, current).name}, AI's guess</button>
    {/if}
    <label class="tx-search">
      <Icon name="search" />
      <input class="field" type="search" aria-label="Search categories" placeholder="Search categories" autocomplete="off" data-first={!host.phone || undefined} bind:value={query} onkeydown={enter} />
    </label>
    <div class="tx-plist">
      {#if wanted}
        {#each hits as c, i (c.id)}
          {@const above = aboveOf(c)}
          <button type="button" class="tx-hit" class:tx-first={i === 0} disabled={host.off} onclick={() => choose(c.id)}>
            <Tile {categories} id={c.id} small />
            <span><b>{c.name}</b><small>{above ? `in ${above.name}` : 'Category'}</small></span>
            {#if c.id === current}<Icon name="check" />{/if}
          </button>
        {/each}
        <button type="button" class="tx-hit" disabled={host.off} onclick={() => name(query.trim())}>
          <Icon name="plus" />
          <span><b>New category “{query.trim()}”</b><small>Of its own, or inside another</small></span>
        </button>
      {:else}
        {#if used.length}
          <h3>Most used</h3>
          <div class="tx-used" role="group" aria-label="Most used">
            {#each used as c (c.id)}{@render chip(c, true)}{/each}
          </div>
        {/if}
        <h3>All categories <span>A category alone is enough</span></h3>
        <div class="tx-branches">
          {#each tops as c (c.id)}
            <div class="tx-branch">
              <button type="button" class="tx-top" style:--c={lookOf(categories, c.id).colour} aria-pressed={c.id === current} data-first={(host.phone && c.id === first) || undefined} disabled={host.off} onclick={() => choose(c.id)}>
                <Tile {categories} id={c.id} small /><b>{c.name}</b>{#if c.id === current}<Icon name="check" />{/if}
              </button>
              <div class="tx-kids">
                {#each under(c.id) as sub (sub.id)}{@render chip(sub, false)}{/each}
              </div>
            </div>
          {/each}
        </div>
        <button type="button" class="nav" onclick={() => name('')}>
          <Icon name="plus" /><span class="lbl">New category</span>
        </button>
      {/if}
    </div>
  {/if}
</div>
