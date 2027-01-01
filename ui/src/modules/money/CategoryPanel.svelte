<!--
  Moving a category or subcategory, changing a subcategory's colour and icon, and removing
  either, which asks where what is in it goes.
-->
<script lang="ts">
  import { tick, untrack } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import type { PanelHost } from '../../lib/modules/types';
  import type { MoneyData } from './adapter';
  import { plural } from './format';
  import LookPick from './LookPick.svelte';
  import Tile from './Tile.svelte';
  import type { MoneyCategory } from './types';

  let {
    id,
    start = 'menu',
    payees,
    transactions,
    removed,
    moved,
    host,
  }: {
    id: string;
    start?: 'menu' | 'remove';
    payees: number;
    transactions: number;
    /** Run once it is gone. */
    removed: () => void;
    /** Run once it stands elsewhere: under `parent`, or on its own. */
    moved: (parent: string | null) => void;
    host: PanelHost;
  } = $props();

  const categories = $derived(host.data<MoneyData>().overview?.categories ?? []);
  const mine = $derived(categories.find((c) => c.id === id));
  const above = $derived(categories.find((c) => c.id === mine?.parent));
  const subs = $derived(categories.filter((c) => c.parent === id).length);
  const others = $derived(
    categories.filter((c) => !c.parent && c.id !== id && c.id !== 'unsorted'),
  );
  let step = $state<'menu' | 'look' | 'remove' | 'to'>(untrack(() => start));
  /** Where what is in it goes: to the category it is under, else Other. */
  const usual = $derived(
    mine?.parent ??
      categories.find((c) => c.id === 'other' && c.id !== id)?.id ??
      'unsorted',
  );
  let chosen = $state<string | null>(null);
  const to = $derived(chosen ?? usual);
  const targets = $derived(categories.filter((c) => c.id !== id && c.parent !== id));
  const toName = $derived(categories.find((c) => c.id === to)?.name ?? 'Not sorted');

  let box = $state<HTMLElement>();
  async function show(next: typeof step) {
    step = next;
    await tick();
    box?.querySelector<HTMLElement>('[data-first]')?.focus();
  }
  // A phone's Back closes one level: the places to move to, or the colours.
  $effect(() => {
    const back =
      step === 'to'
        ? 'remove'
        : step === 'look' || (step === 'remove' && start === 'menu')
          ? 'menu'
          : null;
    host.backStep(
      back
        ? () => {
            void show(back);
            return true;
          }
        : null,
    );
    return () => host.backStep(null);
  });
  const save = (patch: Partial<MoneyCategory>) =>
    host.act('category_save', { ...mine!, ...patch, new: false });
  /** Under another, whose colour it then has; or a category of its own. */
  async function move(parent: MoneyCategory | null) {
    const patch = parent
      ? { parent: parent.id, colour: parent.colour, counts: parent.counts }
      : { parent: null };
    if (!(await save(patch))) return;
    host.close();
    moved(parent?.id ?? null);
  }
  async function remove() {
    if (!(await host.act('category_remove', { id, to }))) return;
    host.close();
    removed();
  }
</script>

{#if mine}
  <div class="tx-catpanel" bind:this={box}>
    {#if step === 'remove'}
      <h2>Remove {mine.name}?</h2>
      <p>
        {#if subs}Its {plural(subs, 'subcategory', 'subcategories')} {subs === 1 ? 'goes' : 'go'} with it. Their{:else}Its{/if}
        {plural(payees, 'payee')} and {plural(transactions, 'payment')} need a new place.
      </p>
      <button type="button" class="tx-moveto" aria-haspopup="true" onclick={() => show('to')}>
        <span>Move them to</span><b>{toName}<Icon name="down" /></b>
      </button>
      <button type="button" class="btn danger" data-first disabled={host.off} onclick={remove}>Remove {mine.name}</button>
      <button type="button" class="btn" onclick={() => host.close()}>Cancel</button>
    {:else if step === 'to'}
      <h2>Move them to</h2>
      <div class="tx-targets">
        {#each targets as c (c.id)}
          <button type="button" class="tx-hit" class:tx-inner={c.parent} aria-pressed={c.id === to} data-first={c.id === to || undefined} onclick={() => { chosen = c.id; void show('remove'); }}>
            <Tile {categories} id={c.id} small /><span><b>{c.name}</b></span>{#if c.id === to}<Icon name="check" />{/if}
          </button>
        {/each}
        {#if !targets.some((c) => c.id === 'unsorted')}
          <button type="button" class="tx-hit" aria-pressed={to === 'unsorted'} onclick={() => { chosen = 'unsorted'; void show('remove'); }}><Tile {categories} id="unsorted" small /><span><b>Not sorted</b></span></button>
        {/if}
      </div>
    {:else if step === 'look'}
      <h2>{mine.name}</h2>
      <LookPick category={mine} disabled={host.off} change={(patch) => void save(patch)} />
      <button type="button" class="btn" data-first onclick={() => show('menu')}>Done</button>
    {:else}
      <h2>{mine.name}</h2>
      {#if above}<p class="sub">Move it, with its {plural(payees, 'payee')}</p>{:else}<p class="sub">Move it into another category, as a subcategory of it</p>{/if}
      <div class="tx-targets">
        {#if above}
          <button type="button" class="tx-hit" data-first disabled={host.off} onclick={() => show('look')}><Tile {categories} {id} small /><span><b>Colour and icon</b></span></button>
          <button type="button" class="tx-hit" disabled={host.off} onclick={() => move(null)}><Icon name="up" /><span><b>Make it a category of its own</b></span></button>
        {/if}
        {#each others.filter((c) => c.id !== mine.parent) as c, i (c.id)}
          <button type="button" class="tx-hit" data-first={(!above && i === 0) || undefined} disabled={host.off} onclick={() => move(c)}><Tile {categories} id={c.id} small /><span><b>Into {c.name}</b></span></button>
        {/each}
      </div>
      {#if above}
        <button type="button" class="nav danger" disabled={host.off} onclick={() => show('remove')}><Icon name="trash" /><span class="lbl">Remove {mine.name}</span></button>
      {/if}
    {/if}
  </div>
{/if}
