<!-- Where an account's money goes: by category, and who gets the most. -->
<script lang="ts">
  import Face from './Face.svelte';
  import { plural, rupees } from './format';
  import { lookOf } from './looks';
  import Tile from './Tile.svelte';
  import type { MoneyCategory, MoneyPaid, MoneyPaidFor } from './types';

  let {
    categories,
    spent,
    payees,
    period,
    category,
    payee,
  }: {
    categories: MoneyCategory[];
    spent: MoneyPaidFor[];
    payees: MoneyPaid[];
    period: string;
    category: (id: string) => void;
    payee: (id: string, name: string) => void;
  } = $props();
  const total = $derived(spent.reduce((n, c) => n + c.amount, 0));
  const share = (amount: number) => (total > 0 ? `${Math.round((amount / total) * 100)}%` : '');
</script>

<section class="surface tx-box" aria-label="Where it goes">
  <header>
    <h3>Where it goes</h3>
    <span>{period}</span>
  </header>
  {#each spent as c (c.category)}
    {#if c.category === null}
      <p class="tx-acline">
        <span class="g">Everything else</span><small>{share(c.amount)}</small><b>{rupees(c.amount)}</b>
      </p>
    {:else}
      {@const id = c.category}
      <button type="button" class="tx-acline" data-at="cat-{id}" onclick={() => category(id)}>
        <Tile {categories} {id} />
        <span class="g">{lookOf(categories, id).name}</span><small>{share(c.amount)}</small><b>{rupees(c.amount)}</b>
      </button>
    {/if}
  {/each}
  {#if payees.length}
    <h4>Most to</h4>
    {#each payees as p (p.face.id)}
      <button type="button" class="tx-acline" data-at="payee-{p.face.id}" onclick={() => payee(p.face.id!, p.face.name)}>
        <Face face={p.face} {categories} category={p.category} size="s" />
        <span class="g">{p.face.name}<small>{plural(p.payments, 'payment')}</small></span><b>{rupees(p.amount)}</b>
      </button>
    {/each}
  {/if}
</section>
