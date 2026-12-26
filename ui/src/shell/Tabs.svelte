<script lang="ts">
  import Icon from '../lib/design/Icon.svelte';
  import { useApp } from './store.svelte';
  import PlaceIcon from './PlaceIcon.svelte';

  const app = useApp();
  const shown = $derived(app.places.slice(0, 4));
  const rest = $derived(app.places.slice(4));
  const waiting = $derived(app.home?.waiting.length ?? 0);

  /** The toasts and the keyboard are placed by how tall the bar came out. */
  let height = $state(0);
  $effect(() => {
    const root = document.documentElement.style;
    root.setProperty('--tabs', `${height}px`);
    return () => root.removeProperty('--tabs');
  });

  function press(place: string) {
    if (app.screen !== place) return void app.go(place);
    const calm = window.matchMedia?.('(prefers-reduced-motion: reduce)').matches;
    document.getElementById('scroll')?.scrollTo?.({ top: 0, behavior: calm ? 'auto' : 'smooth' });
    void app.refresh();
  }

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

<nav id="tabs" aria-label="Places" data-places bind:offsetHeight={height}>
  {#each shown as place (place)}
    {@const count = place === 'home' ? waiting : 0}
    <button
      type="button"
      aria-current={app.screen === place ? 'page' : undefined}
      aria-label={count ? `${app.nameOf(place)}, ${count} waiting` : undefined}
      onclick={() => press(place)}
    >
      <span class="pill">
        <PlaceIcon {place} plain />
        {#if count}<span class="badge" aria-hidden="true">{count}</span>{/if}
      </span>
      <span class="lbl">{app.nameOf(place)}</span>
    </button>
  {/each}
  <button type="button" aria-current={rest.includes(app.screen) ? 'page' : undefined} onclick={more}>
    <span class="pill"><Icon name="more" /></span><span class="lbl">More</span>
  </button>
</nav>
