<!-- One of a few: a month, a category, an account. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import type { PanelHost } from '../../lib/modules/types';
  import type { MoneyData } from './adapter';
  import Tile from './Tile.svelte';

  export type Choice = { value: string; label: string; category?: string };

  let {
    title,
    options,
    value,
    choose,
    host,
  }: {
    title: string;
    options: Choice[];
    value: string;
    choose: (value: string) => void;
    host: PanelHost;
  } = $props();
  const categories = $derived(host.data<MoneyData>().overview?.categories ?? []);
</script>

{#if title}<h2 class="tx-choices-title">{title}</h2>{/if}
<div class="tx-choices">
  {#each options as o, i (o.value)}
    <button
      type="button"
      class="nav"
      aria-pressed={o.value === value}
      data-first={(value ? o.value === value : i === 0) || undefined}
      onclick={() => {
        host.close();
        choose(o.value);
      }}
    >
      {#if o.category}<Tile {categories} id={o.category} small />{/if}
      <span class="lbl">{o.label}</span>
      {#if o.value === value}<Icon name="check" />{/if}
    </button>
  {/each}
</div>
