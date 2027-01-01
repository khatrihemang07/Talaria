<!-- A category's colour and icon, chosen. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import { COLOURS, colourOf, ICON_NAMES } from './looks';
  import type { MoneyCategory, MoneyIcon } from './types';

  let {
    category,
    disabled,
    change,
  }: {
    category: MoneyCategory;
    disabled: boolean;
    change: (patch: Partial<MoneyCategory>) => void;
  } = $props();
</script>

<div class="swatches" role="group" aria-label="Colour">
  {#each COLOURS as [value, label] (value)}
    <button type="button" class="sw" style:--c={colourOf(value)} aria-label={label} title={label} aria-pressed={category.colour === value} {disabled} onclick={() => change({ colour: value })}>
      {#if category.colour === value}<Icon name="check" />{/if}
    </button>
  {/each}
</div>
<div class="iconpick" role="group" aria-label="Icon">
  <!-- The question mark is Not sorted's. -->
  {#each Object.entries(ICON_NAMES).filter(([value]) => value !== 'question') as [value, look] (value)}
    <button type="button" class="ibtn" aria-label="{look.label} icon" title={look.label} aria-pressed={category.icon === value} {disabled} onclick={() => change({ icon: value as MoneyIcon })}><Icon name={look.icon} /></button>
  {/each}
</div>
