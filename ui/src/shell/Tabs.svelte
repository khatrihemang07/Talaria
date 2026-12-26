<script lang="ts">
  import Icon from '../lib/design/Icon.svelte';
  import { useApp } from './store.svelte';
  import PlaceIcon from './PlaceIcon.svelte';

  const app = useApp();
  // With nothing on, Settings is a tab of its own; otherwise it lives under More.
  const few = $derived(app.places.length === 1);
  const shown = $derived(app.places.slice(0, 4));
  const rest = $derived(app.places.slice(4));

  function more() {
    app.open({
      kind: 'menu',
      label: 'More',
      anchor: null,
      rows: [
        ...rest.map((p) => ({
          label: app.nameOf(p),
          icon: app.ui(p)?.icon ?? ('gear' as const),
          run: () => void app.go(p),
        })),
        { label: app.themeSwitch.label, icon: app.themeSwitch.icon, run: () => app.toggleTheme() },
        { label: 'Settings', icon: 'gear' as const, run: () => app.openSettings() },
      ],
    });
  }
</script>

<nav id="tabs" aria-label="Places" data-places>
  {#each shown as place (place)}
    <button type="button" aria-current={app.screen === place ? 'page' : undefined} onclick={() => app.go(place)}>
      <PlaceIcon {place} plain />
      <span>{app.nameOf(place)}</span>
    </button>
  {/each}
  {#if few}
    <button type="button" onclick={() => app.openSettings()}><Icon name="gear" /><span>Settings</span></button>
  {:else}
    <button type="button" aria-current={rest.includes(app.screen) ? 'page' : undefined} onclick={more}>
      <Icon name="more" /><span>More</span>
    </button>
  {/if}
</nav>
