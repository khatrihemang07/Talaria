<script lang="ts">
  import Icon from '../lib/design/Icon.svelte';
  import type { Figure } from '../lib/client/bindings';
  import { useApp } from '../shell/store.svelte';

  let { module, figure }: { module: string; figure: Figure } = $props();
  const app = useApp();
  const COLOURS = 4;
  /** A segment that names its colour has that one; else the module's choice, in order. */
  const colour = (i: number) => {
    const named = figure.bar?.segments[i]?.colour;
    if (named) {
      // A colour a part before already has is drawn lighter, so the two can be told apart.
      const again = figure.bar!.segments.slice(0, i).some((s) => s.colour === named);
      return again
        ? `color-mix(in srgb, var(--cat-${named}) 45%, var(--soft))`
        : `var(--cat-${named})`;
    }
    return `var(--c${app.ui(module)?.figureColours?.[i] ?? (i % COLOURS) + 1})`;
  };
  /** Small whole counts read as a line of stages; anything else as a two-column legend. */
  const counts = $derived(figure.bar?.segments.every((s) => /^\d{1,3}$/.test(s.display)) ?? false);
</script>

<p class="fig"><b>{figure.value}</b> {figure.unit}</p>
{#if figure.bar}
  {@const bar = figure.bar}
  {@const scale = Math.max(bar.total, bar.segments.reduce((sum, s) => sum + s.value, 0)) || 1}
  <div class="bar" aria-hidden="true">
    {#each bar.segments as s, i (s.label)}
      {#if s.value > 0}<i style="width:{(s.value / scale) * 100}%;background:{colour(i)}"></i>{/if}
    {/each}
  </div>
{/if}
{#if figure.detail}<p class="sub">{figure.detail}</p>{/if}
{#if figure.bar}
  <!-- Amounts named by colour stand one to a line, or they drop under some names only. -->
  <div class={counts ? 'stagel' : 'legend'} class:named={figure.bar.segments.every((s) => s.colour)}>
    {#each figure.bar.segments as s, i (s.label)}
      <div>
        <i style="background:{colour(i)}" aria-hidden="true"></i>
        {#if counts}<b>{s.display}</b> {s.label}{:else}{s.label}<b>{s.display}</b>{/if}
      </div>
    {/each}
  </div>
{/if}
{#if figure.link}
  {@const link = figure.link}
  <button type="button" class="meet" aria-haspopup="dialog" onclick={() => app.modal.open(link.item)}>
    <span>{link.label}</span><Icon name="chevron" />
  </button>
{/if}
