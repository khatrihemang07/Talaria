<script lang="ts">
  import type { Action, BodyHost } from '../../lib/modules/types';
  import { money } from '../format';
  import type { Payment } from './adapter';
  import Categories from './Categories.svelte';

  let {
    transaction: t,
    categories,
    total,
    pick,
    host,
  }: {
    transaction: Payment;
    categories: string[];
    total: string | null;
    pick: (category: string) => Action;
    host: BodyHost;
  } = $props();
</script>

<p class="amount">{money(t.amount)}</p>
<div>
  <span class="label">{t.category ? 'Category' : 'Choose a category'}</span>
  <Categories {categories} current={t.category} suggest={t.suggest} numbered={host.keyHints} disabled={host.off} onpick={(c) => host.run(pick(c))} />
</div>
{#if t.category && total}<p class="sub">{t.category} is {total} this month.</p>{/if}
