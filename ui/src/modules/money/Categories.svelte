<!-- Add, rename, recolour and remove categories, and say which count as spent. -->
<script lang="ts">
  import { tick } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import Switch from '../../lib/design/Switch.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import { SETTING } from '../../shell/setting-names';
  import Choose from './Choose.svelte';
  import { plural } from './format';
  import { COLOURS, colourOf, ICON_NAMES } from './looks';
  import type { MoneyCategory, MoneyCategoryUse, MoneyIcon } from './types';

  let { categories, host }: { categories: MoneyCategoryUse[]; host: ScreenHost } = $props();
  // Not sorted cannot be changed.
  const shown = $derived(categories.filter((c) => c.category.id !== 'unsorted'));
  let editing = $state<string | null>(null);
  let removing = $state<string | null>(null);
  let to = $state('other');
  let added = $state('');
  let wrong = $state('');
  let list = $state<HTMLElement>();

  const save = (c: MoneyCategory, patch: Partial<MoneyCategory>) =>
    host.act('category_save', { ...c, ...patch, new: false });
  function rename(input: HTMLTextAreaElement, c: MoneyCategory) {
    const name = input.value.trim();
    if (!name) input.value = c.name;
    else if (name !== c.name) void save(c, { name }).then((ok) => ok || (input.value = c.name));
  }
  async function add(event: SubmitEvent) {
    event.preventDefault();
    const name = added.trim();
    wrong = !name
      ? 'Give it a name.'
      : categories.some((c) => c.category.name.toLowerCase() === name.toLowerCase())
        ? 'There is a category of that name.'
        : '';
    if (wrong) return;
    const input = { id: crypto.randomUUID(), new: true, name, counts: true };
    if (await host.act('category_save', { ...input, colour: 'grey', icon: 'dots' })) added = '';
  }
  async function ask(c: MoneyCategory) {
    removing = c.id;
    to = categories.find((x) => x.category.id === 'other' && x.category.id !== c.id)?.category.id ?? 'unsorted';
    await tick();
    document.getElementById('tx-move-to')?.focus();
  }
  async function remove(id: string) {
    const at = shown.findIndex((c) => c.category.id === id);
    const next = (shown[at + 1] ?? shown[at - 1])?.category.id;
    if (!(await host.act('category_remove', { id, to }))) return;
    removing = editing = null;
    await tick();
    if (next) list?.querySelector<HTMLElement>(`[data-cat="${next}"]`)?.focus();
  }
</script>

<div class="group tx-cats" data-set={SETTING.moneyCategories} bind:this={list}>
  <h3 class="sr">Categories</h3>
  <div class="cathead" aria-hidden="true"><span>Category</span><span>Count as spent</span></div>
  {#each shown as use (use.category.id)}
    {@const c = use.category}
    <div class="catbox">
      <div class="catrow">
        <button type="button" class="tilebtn" data-cat={c.id} aria-label="Icon and colour of {c.name}" aria-expanded={editing === c.id} onclick={() => (editing = editing === c.id ? null : c.id)}>
          <span class="tx-tile" style:--c={colourOf(c.colour)} aria-hidden="true"><Icon name={ICON_NAMES[c.icon].icon} /></span>
        </button>
        <textarea class="field bare" rows="1" aria-label="Name of {c.name}" value={c.name} maxlength="30" readonly={host.off} onchange={(e) => rename(e.currentTarget, c)} onkeydown={(e) => e.key === 'Enter' && (e.preventDefault(), e.currentTarget.blur())}></textarea>
        <!-- A subcategory counts as its category does. -->
        {#if !c.parent}<Switch label="Count {c.name} as spent" checked={c.counts} disabled={host.off} onchange={(counts) => save(c, { counts })} />{/if}
      </div>
      {#if editing === c.id}
        <div class="editing">
          <p class="sub">{plural(use.payees, 'payee')}, {plural(use.transactions, 'transaction')}</p>
          <div class="swatches" role="group" aria-label="Colour">
            {#each COLOURS as [value, label] (value)}
              <button type="button" class="sw" style:--c={colourOf(value)} aria-label={label} title={label} aria-pressed={c.colour === value} disabled={host.off} onclick={() => save(c, { colour: value })}>
                {#if c.colour === value}<Icon name="check" />{/if}
              </button>
            {/each}
          </div>
          <div class="iconpick" role="group" aria-label="Icon">
            {#each Object.entries(ICON_NAMES) as [value, look] (value)}
              <button type="button" class="ibtn" aria-label="{look.label} icon" title={look.label} aria-pressed={c.icon === value} disabled={host.off} onclick={() => save(c, { icon: value as MoneyIcon })}><Icon name={look.icon} /></button>
            {/each}
          </div>
          {#if removing === c.id}
            <div class="move">
              <Choose id="tx-move-to" label="Move its payees to" value={to} options={[...categories.filter((x) => x.category.id !== c.id && x.category.parent !== c.id && x.category.id !== 'unsorted').map((x) => ({ value: x.category.id, label: x.category.name })), { value: 'unsorted', label: 'Not sorted' }]} {host} onchange={(v) => (to = v)} />
              <button type="button" class="btn danger" disabled={host.off} onclick={() => remove(c.id)}>Remove {c.name}</button>
              <button type="button" class="btn" onclick={() => (removing = null)}>Cancel</button>
            </div>
          {:else}
            <div class="move">
              <button type="button" class="btn danger" disabled={host.off} onclick={() => ask(c)}><Icon name="trash" />Remove category</button>
            </div>
          {/if}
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
