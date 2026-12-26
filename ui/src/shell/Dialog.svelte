<script lang="ts">
  import { onMount, type Snippet } from 'svelte';
  import { type Layer, useApp } from './store.svelte';

  let {
    layer,
    kind,
    label = undefined,
    labelledby = undefined,
    id = undefined,
    clear = false,
    style = undefined,
    initial = '[data-first]',
    element = $bindable(undefined),
    children,
  }: {
    layer: Layer;
    kind: string;
    label?: string;
    labelledby?: string;
    id?: string;
    /** No dimming behind, as for a menu under its button. */
    clear?: boolean;
    style?: string;
    initial?: string;
    element?: HTMLElement;
    children: Snippet;
  } = $props();

  const app = useApp();
  const top = $derived(app.top?.id === layer.id);

  onMount(() => {
    const first = element?.querySelector<HTMLElement>(initial);
    (first ?? element)?.focus({ preventScroll: true });
  });
</script>

<!-- Escape and Back close dialogs from the keyboard; the scrim is the pointer's way. -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="scrim" class:menuscrim={clear} inert={!top} onclick={() => app.close(layer)}></div>
<div
  class="dialog {kind}"
  role="dialog"
  aria-modal="true"
  aria-label={label}
  aria-labelledby={labelledby}
  tabindex="-1"
  data-layer={layer.id}
  {id}
  {style}
  inert={!top}
  bind:this={element}
>
  {@render children()}
</div>
