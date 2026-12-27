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
      <!-- A bar whose parts name their colours means the same small, and its sentence fits a wide card. -->
      {@const bar = f.figure.bar?.segments.every((s) => s.colour) ? f.figure.bar : null}
      {@const more = bar ? f.figure.detail : null}
      <button type="button" aria-label="{app.nameOf(f.module)}: {f.figure.value} {label}{more ? `. ${more}` : ''}" onclick={() => app.go(f.module)}>
        <b>{f.figure.value}</b><span>{label}</span>
        {#if bar}
          <span class="minibar" aria-hidden="true">
            {#each bar.segments as s (s.label)}
              <i style="flex-grow:{s.value};background:var(--cat-{s.colour})"></i>
            {/each}
          </span>
        {/if}
        {#if more}<span class="minidetail">{more}</span>{/if}
      </button>
    {/each}
  </div>
{/if}
