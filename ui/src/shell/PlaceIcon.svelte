<script lang="ts">
  import Icon from '../lib/design/Icon.svelte';
  import Tile from '../lib/design/Tile.svelte';
  import { useApp } from './store.svelte';

  let { place, plain = false }: { place: string; plain?: boolean } = $props();
  const app = useApp();
  const ui = $derived(app.ui(place));
</script>

{#if place === 'home'}
  <Icon name="today" />
{:else if plain}
  <Icon name={ui?.icon ?? 'gear'} />
{:else}
  <Tile icon={ui?.icon ?? 'gear'} tint={ui?.tint ?? 'grey'} />
{/if}
