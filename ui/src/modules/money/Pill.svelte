<!-- What a payment counts as, which pressing it changes. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import { lookOf } from './looks';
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

  const look = $derived(lookOf(categories, category));
  const still = $derived(
    way === 'transfer'
      ? { icon: 'swap' as const, name: 'Transfer', colour: undefined }
      : way === 'loan'
        ? { icon: 'bank' as const, name: 'In the loan', colour: undefined }
        : way === 'in'
          ? { icon: 'incoming' as const, name: 'Money in', colour: 'var(--money-in)' }
          : null,
  );
</script>

{#if still}
  <span class="tx-pill" class:big style:--c={still.colour} title={still.name}>
    <Icon name={still.icon} /><span>{still.name}</span>
  </span>
{:else if change}
  <button type="button" class="tx-pill" class:big style:--c={look.colour} aria-label="Category: {look.name}. Change" aria-haspopup="dialog" title={look.name} {disabled} onclick={(e) => change(e.currentTarget)}>
    <Icon name={look.icon} /><span>{look.name}</span>{#if big}<Icon name="down" />{/if}
  </button>
{:else}
  <span class="tx-pill" class:big style:--c={look.colour} title={look.name}>
    <Icon name={look.icon} /><span>{look.name}</span>
  </span>
{/if}
