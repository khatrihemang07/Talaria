<!-- A category's mark. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import { lookOf } from './looks';
  import type { MoneyCategory } from './types';

  let {
    categories,
    id,
    small = false,
  }: { categories: MoneyCategory[]; id: string | null; small?: boolean } = $props();
  const look = $derived(lookOf(categories, id));
</script>

<span class="tx-tile" class:small style:--c={look.colour} aria-hidden="true"><Icon name={look.icon} /></span>
