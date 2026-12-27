<script lang="ts">
  import { onMount, type Snippet } from 'svelte';
  import { useApp } from '../shell/store.svelte';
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
  const MARKED_FOR = 2200;
  let row = $state<HTMLElement>();
  let marked = $state(false);

  function pressSwitch(event: MouseEvent) {
    if ((event.target as Element).closest('button, input, select, textarea, a')) return;
    row?.querySelector<HTMLElement>(':scope > [role="switch"]')?.click();
  }

  // Arriving from search: show where the setting is.
  onMount(() => {
    if (app.settingsMark !== name) return;
    marked = true;
    row?.scrollIntoView({ block: 'center' });
    row?.querySelector<HTMLElement>('button, input, select, textarea')?.focus({ preventScroll: true });
    const timer = setTimeout(() => {
      marked = false;
      app.settingsMark = null;
    }, MARKED_FOR);
    return () => clearTimeout(timer);
  });
</script>

{#snippet said()}
  {#if !quiet}<span class="saved" aria-live="polite">{saved.name === name ? 'Saved' : ''}</span>{/if}
{/snippet}

<!-- Pressing the row presses its switch, which stays the one control for keyboards and readers. -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="set" class:col={column} class:marked data-set={name} bind:this={row} onclick={pressSwitch}>
  <div class="l">
    <b>{name}</b>
    {#if help}<small>{help}</small>{/if}
  </div>
  <!-- Beside a control its room comes first, so controls end in one line; under a tall row, last. -->
  {#if !column}{@render said()}{/if}
  {@render control?.()}
  {#if column}{@render said()}{/if}
</div>
