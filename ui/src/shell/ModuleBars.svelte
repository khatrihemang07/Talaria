<!-- What a module has going on, above every screen but its own list. -->
<script lang="ts">
  import { useApp } from './store.svelte';
  import { screenHost } from './screen-host';

  const app = useApp();
  const bars = $derived(
    app.loading || app.error || app.noEngine || app.outdated
      ? []
      : app.active.flatMap((m) => {
          const own = app.screen === m.id && !app.page;
          if (own || !app.isOn(m.id) || !(m.id in app.data)) return [];
          const shown = app.page?.module === m.id ? app.page.id : null;
          const bar = app.ui(m.id)?.bar?.(app.moduleData(m.id), shown);
          return bar ? [{ id: m.id, ...bar }] : [];
        }),
  );
  /** Toasts and the New button stand above it. */
  let height = $state(0);
  $effect(() => {
    const root = document.documentElement.style;
    root.setProperty('--bar', `${bars.length ? height : 0}px`);
    return () => root.removeProperty('--bar');
  });
</script>

{#if bars.length}
  <div class="modulebars" bind:offsetHeight={height}>
    {#each bars as bar (bar.id)}
      {@const Bar = bar.component}
      <Bar {...bar.props} host={screenHost(app, bar.id)} />
    {/each}
  </div>
{/if}
