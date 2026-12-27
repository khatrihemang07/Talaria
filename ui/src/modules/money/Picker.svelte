<!--
  Choosing a category, for one payment, several, or everything paid to someone. With one payment of
  a payee paid before, it asks which of the two is meant.
-->
<script lang="ts">
  import { tick } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import type { PanelHost } from '../../lib/modules/types';
  import type { MoneyData } from './adapter';
  import { plural } from './format';
  import { lookOf } from './looks';
  import Tile from './Tile.svelte';

  let {
    title,
    current = null,
    ids = [],
    payee = null,
    after = undefined,
    host,
  }: {
    title: string;
    current?: string | null;
    /** The payments. Empty with a payee, for everything paid to them. */
    ids?: string[];
    payee?: { id: string; name: string; payments: number } | null;
    /** Run once the payments are moved. */
    after?: () => void;
    host: PanelHost;
  } = $props();

  const categories = $derived(host.data<MoneyData>().overview?.categories ?? []);
  // Not sorted can be left, never chosen.
  const shown = $derived(categories.filter((c) => c.id !== 'unsorted' || current === 'unsorted'));
  let chosen = $state<string | null>(null);
  let box = $state<HTMLElement>();
  let naming = $state(false);
  let added = $state('');
  let wrong = $state('');

  async function focus(selector: string) {
    await tick();
    box?.querySelector<HTMLElement>(selector)?.focus();
  }
  async function add(event: SubmitEvent) {
    event.preventDefault();
    const name = added.trim();
    wrong = !name
      ? 'Give it a name.'
      : categories.some((c) => c.name.toLowerCase() === name.toLowerCase())
        ? 'There is a category of that name.'
        : '';
    if (wrong) return focus('input');
    const input = { id: crypto.randomUUID(), new: true, name, counts: true };
    if (!(await host.act('category_save', { ...input, colour: 'grey', icon: 'dots' }))) return;
    naming = false;
    await choose(input.id);
  }

  async function choose(category: string) {
    if (category === current) return host.close();
    if (ids.length === 1 && payee && payee.payments > 1) {
      chosen = category;
      return focus('.btn');
    }
    if (ids.length) move(category, false);
    else if (payee) {
      host.close();
      void host.act('place', { id: payee.id, category });
    }
  }

  function move(category: string, all: boolean) {
    host.close();
    after?.();
    void host.act('categorise', { ids, category, payee: all });
  }
</script>

<div class="tx-picker" bind:this={box}>
  {#if chosen && payee}
    <h2>Move to {lookOf(categories, chosen).name}</h2>
    <button type="button" class="btn primary" disabled={host.off} onclick={() => move(chosen!, true)}>All payments to {payee.name}</button>
    <p class="sub">{plural(payee.payments, 'payment')}, and those still to come</p>
    <button type="button" class="btn" disabled={host.off} onclick={() => move(chosen!, false)}>Only this one</button>
  {:else if naming}
    <h2>New category</h2>
    <form class="tx-form" onsubmit={add}>
      <input class="field" aria-label="New category name" placeholder="Name" maxlength="30" bind:value={added} />
      {#if wrong}<p class="err" role="alert">{wrong}</p>{/if}
      <button type="submit" class="btn primary" disabled={host.off}>Add</button>
      <button type="button" class="btn" onclick={() => { naming = false; void focus('.tx-pick'); }}>Cancel</button>
    </form>
  {:else}
    <h2>{title}</h2>
    <div class="tx-picks">
      {#each shown as c, i (c.id)}
        <button type="button" class="tx-pick" style:--c={lookOf(categories, c.id).colour} aria-pressed={c.id === current} data-first={(current ? c.id === current : i === 0) || undefined} disabled={host.off} onclick={() => choose(c.id)}>
          <Tile {categories} id={c.id} />
          <span>{c.name}</span>
          {#if c.id === current}<Icon name="check" />{/if}
        </button>
      {/each}
    </div>
    <button type="button" class="nav" onclick={() => { naming = true; wrong = ''; void focus('input'); }}>
      <Icon name="plus" /><span class="lbl">New category</span>
    </button>
  {/if}
</div>
