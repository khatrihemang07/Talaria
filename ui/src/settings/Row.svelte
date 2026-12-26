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

<div class="set" class:col={column} class:marked data-set={name} bind:this={row}>
  <div class="l">
    <b>{name}</b>
    {#if help}<small>{help}</small>{/if}
  </div>
  {@render control?.()}
  {#if !quiet}<span class="saved" aria-live="polite">{saved.name === name ? 'Saved' : ''}</span>{/if}
</div>
