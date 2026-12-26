<script lang="ts">
  import { useApp } from '../shell/store.svelte';

  const app = useApp();
  const figures = $derived(
    app.shownFigureIds.flatMap((id) => {
      const found = app.home?.figures.find((f) => f.module === id);
      return found ? [found] : [];
    }),
  );
</script>

{#if !app.settings.figuresCollapsed && figures.length}
  <div class="minis">
    {#each figures as f (f.module)}
      {@const label = app.ui(f.module)?.miniLabel?.(f.figure) ?? f.figure.unit}
      <button type="button" aria-label="{app.nameOf(f.module)}: {f.figure.value} {label}" onclick={() => app.go(f.module)}>
        <b>{f.figure.value}</b><span>{label}</span>
      </button>
    {/each}
  </div>
{/if}
