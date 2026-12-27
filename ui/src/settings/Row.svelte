<script lang="ts">
  import type { Snippet } from 'svelte';
  import { useApp } from '../shell/store.svelte';
  import { found } from './mark';
  import { useSaved } from './saved.svelte';

  let {
    name,
    help = null,
    column = false,
    quiet = false,
    control,
  }: {
    name: string;
    help?: string | null;
    column?: boolean;
    /** Nothing to save here, so no room is kept for "Saved". */
    quiet?: boolean;
    control?: Snippet;
  } = $props();

  const app = useApp();
  const saved = useSaved();
  let row = $state<HTMLElement>();

  function pressSwitch(event: MouseEvent) {
    if ((event.target as Element).closest('button, input, select, textarea, a')) return;
    row?.querySelector<HTMLElement>(':scope > [role="switch"]')?.click();
  }
</script>

{#snippet said()}
  {#if !quiet}<span class="saved" aria-live="polite">{saved.name === name ? 'Saved' : ''}</span>{/if}
{/snippet}

<!-- Pressing the row presses its switch, which stays the one control for keyboards and readers. -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="set" class:col={column} data-set={name} bind:this={row} onclick={pressSwitch} {@attach found(app, name)}>
  <div class="l">
    <b>{name}</b>
    {#if help}<small>{help}</small>{/if}
  </div>
  <!-- Beside a control its room comes first, so controls end in one line; under a tall row, last. -->
  {#if !column}{@render said()}{/if}
  {@render control?.()}
  {#if column}{@render said()}{/if}
</div>
