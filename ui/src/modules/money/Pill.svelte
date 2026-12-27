<!-- What a payment counts as, which pressing it changes. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import { pillOf } from './looks';
  import type { MoneyCategory, MoneyWay } from './types';

  let {
    way,
    category,
    categories,
    big = false,
    change = undefined,
    disabled = false,
  }: {
    way: MoneyWay;
    category: string | null;
    categories: MoneyCategory[];
    big?: boolean;
    change?: (anchor: HTMLElement) => void;
    disabled?: boolean;
  } = $props();

  const look = $derived(pillOf(categories, way, category));
  const counted = $derived(way === 'out' || way === 'refund');
</script>

{#if counted && change}
  <button type="button" class="tx-pill" class:big style:--c={look.colour} aria-label="Category: {look.name}. Change" aria-haspopup="dialog" title={look.name} {disabled} onclick={(e) => change(e.currentTarget)}>
    <Icon name={look.icon} /><span>{look.name}</span>{#if big}<Icon name="down" />{/if}
  </button>
{:else}
  <span class="tx-pill" class:big style:--c={look.colour} title={look.name}>
    <Icon name={look.icon} /><span>{look.name}</span>
  </span>
{/if}
