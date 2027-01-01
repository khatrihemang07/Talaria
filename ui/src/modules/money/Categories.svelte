<!--
  Categories and their subcategories: add, rename, recolour, move and remove at both levels, and
  say which categories count as spent.
-->
<script lang="ts">
  import { tick } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import Switch from '../../lib/design/Switch.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import { SETTING } from '../../shell/setting-names';
  import CategoryPanel from './CategoryPanel.svelte';
  import { plural } from './format';
  import LookPick from './LookPick.svelte';
  import { colourOf, ICON_NAMES } from './looks';
  import type { MoneyCategory, MoneyCategoryUse } from './types';

  let { categories, host }: { categories: MoneyCategoryUse[]; host: ScreenHost } = $props();
  // Not sorted cannot be changed.
  const shown = $derived(categories.filter((c) => c.category.id !== 'unsorted'));
  const tops = $derived(shown.filter((c) => !c.category.parent));
  const under = (id: string) => shown.filter((c) => c.category.parent === id);
  /** The one category whose subcategories show, and the one being edited. */
  let folded = $state<string | null>(null);
  let editing = $state<string | null>(null);
  let added = $state('');
  let wrong = $state('');
  let addedSub = $state('');
  let wrongSub = $state('');
  let list = $state<HTMLElement>();

  function unfold(id: string) {
    folded = folded === id ? null : id;
    editing = null;
    addedSub = wrongSub = '';
  }
  function edit(id: string) {
    editing = editing === id ? null : id;
    folded = null;
  }
  const save = (c: MoneyCategory, patch: Partial<MoneyCategory>) =>
    host.act('category_save', { ...c, ...patch, new: false });
  function rename(input: HTMLInputElement, c: MoneyCategory) {
    const name = input.value.trim();
    if (!name) input.value = c.name;
    else if (name !== c.name) void save(c, { name }).then((ok) => ok || (input.value = c.name));
  }
  const enter = (e: KeyboardEvent) =>
    e.key === 'Enter' && (e.preventDefault(), (e.currentTarget as HTMLElement).blur());

  const refused = (name: string) =>
    !name
      ? 'Give it a name.'
      : categories.some((c) => c.category.name.toLowerCase() === name.toLowerCase())
        ? 'There is a category of that name.'
        : '';
  const create = (name: string, parent: MoneyCategory | null) =>
    host.act('category_save', {
      id: crypto.randomUUID(),
      new: true,
      name,
      colour: parent?.colour ?? 'grey',
      icon: parent?.icon ?? 'dots',
      counts: parent?.counts ?? true,
      parent: parent?.id ?? null,
    });
  async function add(event: SubmitEvent) {
    event.preventDefault();
    const name = added.trim();
    wrong = refused(name);
    if (!wrong && (await create(name, null))) added = '';
  }
  async function addSub(event: SubmitEvent, parent: MoneyCategory) {
    event.preventDefault();
    const name = addedSub.trim();
    wrongSub = refused(name);
    if (!wrongSub && (await create(name, parent))) addedSub = '';
  }

  /** Where the keyboard goes once `id` is gone: to the next, else the one before. */
  function gone(id: string) {
    const mine = categories.find((c) => c.category.id === id)?.category;
    const beside = shown.filter((c) => c.category.parent === mine?.parent);
    const at = beside.findIndex((c) => c.category.id === id);
    const next = (beside[at + 1] ?? beside[at - 1])?.category.id ?? mine?.parent;
    return async () => {
      editing = null;
      await tick();
      list?.querySelector<HTMLElement>(`[data-cat="${next}"]`)?.focus();
    };
  }
  /** The button it was moved with has gone: its new place takes the keyboard, once it is read. */
  let sought = $state<{ id: string; parent: string | null } | null>(null);
  function moved(id: string, parent: string | null) {
    folded = parent;
    editing = null;
    sought = { id, parent };
  }
  $effect(() => {
    const want = sought;
    const now = want && categories.find((c) => c.category.id === want.id)?.category;
    if (!want || !now || (now.parent ?? null) !== want.parent) return;
    void tick().then(() => {
      list?.querySelector<HTMLElement>(`[data-cat="${want.id}"]`)?.focus();
      sought = null;
    });
  });
  function panel(use: MoneyCategoryUse, start: 'menu' | 'remove') {
    const { id, name } = use.category;
    host.panel({
      kind: 'modal',
      label: start === 'remove' ? `Remove ${name}` : `Move ${name}`,
      component: CategoryPanel,
      props: {
        id,
        start,
        payees: use.payees,
        transactions: use.transactions,
        removed: gone(id),
        moved: (parent: string | null) => moved(id, parent),
      },
    });
  }
</script>

<div class="group tx-cats" data-set={SETTING.moneyCategories} bind:this={list}>
  <h3 class="sr">Categories</h3>
  <div class="cathead" aria-hidden="true"><span>Category</span><span>Count as spent</span></div>
  {#each tops as use (use.category.id)}
    {@const c = use.category}
    {@const subs = under(c.id)}
    <div class="catbox">
      <div class="catrow">
        <button type="button" class="tx-unfold" aria-label="Subcategories of {c.name}" aria-expanded={folded === c.id} onclick={() => unfold(c.id)}>
          <Icon name={folded === c.id ? 'down' : 'chevron'} />
        </button>
        <button type="button" class="tilebtn" data-cat={c.id} aria-label="Edit {c.name}" aria-expanded={editing === c.id} onclick={() => edit(c.id)}>
          <span class="tx-tile" style:--c={colourOf(c.colour)} aria-hidden="true"><Icon name={ICON_NAMES[c.icon].icon} /></span>
        </button>
        <span class="tx-nm"><b>{c.name}</b><small>{subs.length ? plural(subs.length, 'subcategory', 'subcategories') : 'No subcategories'}</small></span>
        <Switch label="Count {c.name} as spent" checked={c.counts} disabled={host.off} onchange={(counts) => save(c, { counts })} />
      </div>
      {#if folded === c.id}
        <div class="tx-kids">
          {#each subs as s (s.category.id)}
            <div class="tx-kid">
              <input class="field bare" aria-label="Name of {s.category.name}" value={s.category.name} maxlength="30" readonly={host.off} onchange={(e) => rename(e.currentTarget, s.category)} onkeydown={enter} />
              <small>{plural(s.payees, 'payee')}</small>
              <button type="button" class="ibtn" data-cat={s.category.id} aria-label="Move or remove {s.category.name}" aria-haspopup="dialog" onclick={() => panel(s, 'menu')}><Icon name="more" /></button>
            </div>
          {/each}
          <form class="tx-addkid" onsubmit={(e) => addSub(e, c)}>
            <input class="field" aria-label="New subcategory of {c.name}" placeholder="New in {c.name}" maxlength="30" bind:value={addedSub} />
            <button type="submit" class="btn" disabled={host.off}>Add</button>
          </form>
          {#if wrongSub}<p class="err" role="alert">{wrongSub}</p>{/if}
        </div>
      {/if}
      {#if editing === c.id}
        <div class="editing">
          <input class="field" aria-label="Name" value={c.name} maxlength="30" readonly={host.off} onchange={(e) => rename(e.currentTarget, c)} onkeydown={enter} />
          <LookPick category={c} disabled={host.off} change={(patch) => void save(c, patch)} />
          {#if subs.length}<p class="sub">To move it into another category, move or remove its subcategories first.</p>{/if}
          <div class="move">
            {#if !subs.length}
              <button type="button" class="btn" aria-haspopup="dialog" disabled={host.off} onclick={() => panel(use, 'menu')}>Move into another category</button>
            {/if}
            <button type="button" class="btn danger" aria-haspopup="dialog" disabled={host.off} onclick={() => panel(use, 'remove')}><Icon name="trash" />Remove category</button>
          </div>
        </div>
      {/if}
    </div>
  {/each}
</div>
<form class="group tx-form tx-addrow" onsubmit={add}>
  <input class="field" aria-label="New category name" placeholder="New category" maxlength="30" bind:value={added} />
  <button type="submit" class="btn" disabled={host.off}>Add</button>
  {#if wrong}<p class="err" role="alert">{wrong}</p>{/if}
</form>
