<!-- Who a payment is with: initials for a person, an icon for anything else. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import { hueOf, initials, lookOf } from './looks';
  import type { MoneyCategory, MoneyFace } from './types';

  let {
    face,
    categories,
    category = null,
    size = '',
    incoming = false,
  }: {
    face: MoneyFace;
    categories: MoneyCategory[];
    category?: string | null;
    size?: '' | 's' | 'l' | 'xl';
    incoming?: boolean;
  } = $props();

  const look = $derived(lookOf(categories, category));
  const person = $derived(face.kind === 'person' && !!face.id && !incoming);
  const icon = $derived(
    !face.id ? 'swap' : incoming ? 'incoming' : face.kind === 'bank' || !category ? 'bank' : look.icon,
  );
</script>

{#if person}
  <span class="tx-face person {size}" style:--h={hueOf(face)} aria-hidden="true">{initials(face.name)}</span>
{:else}
  <span class="tx-face {size}" style:--c={incoming ? 'var(--money-in)' : category ? look.colour : 'var(--cat-grey)'} aria-hidden="true">
    <Icon name={icon} />
  </span>
{/if}
