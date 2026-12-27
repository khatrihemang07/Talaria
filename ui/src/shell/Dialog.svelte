<script lang="ts">
  import { onMount, type Snippet } from 'svelte';
  import { type Layer, useApp } from './store.svelte';
  import { arrive, depart, lift, type Look, moves } from './motion';
  import { type Pager, sheet } from './sheet';

  let {
    layer,
    kind,
    label = undefined,
    labelledby = undefined,
    id = undefined,
    clear = false,
    style = undefined,
    from = null,
    initial = '[data-first]',
    pager = undefined,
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
    /** The button it opens out of, sharing its top right corner. */
    from?: DOMRect | null;
    initial?: string;
    /** Pages to turn sideways, in a sheet. */
    pager?: Pager;
    element?: HTMLElement;
    children: Snippet;
  } = $props();

  const app = useApp();
  const top = $derived(app.top?.id === layer.id);

  const look = $derived.by((): Look => {
    if (from) return 'unfold';
    // It slides in by its own style.
    if (kind === 'drawer') return 'still';
    if (app.mode === 'desk') return 'still';
    if (app.mode === 'tablet' || kind === 'confirm') return 'centre';
    if (kind === 'settings') return 'push';
    return kind === 'find' ? 'page' : 'sheet';
  });

  /** Marks a sheet's content as scrolled, which fades it out under the header. */
  function scrolled(e: Event) {
    const body = e.target as HTMLElement;
    if (body.classList.contains('mbody')) body.classList.toggle('under', body.scrollTop > 2);
  }

  // The drawer came in from the left, and is pushed back the same way.
  let pushed: { x: number; y: number } | null = null;
  function touched(e: TouchEvent) {
    const t = e.touches.length === 1 ? e.touches[0] : undefined;
    pushed = kind === 'drawer' && top && t ? { x: t.clientX, y: t.clientY } : null;
  }
  function letGo(e: TouchEvent) {
    const t = e.changedTouches[0];
    if (!pushed || !t) return;
    const dx = t.clientX - pushed.x;
    if (dx < -60 && -dx > Math.abs(t.clientY - pushed.y) * 2) app.close(layer);
    pushed = null;
  }

  onMount(() => {
    const first = element?.querySelector<HTMLElement>(initial);
    (first ?? element)?.focus({ preventScroll: true });
  });
</script>

<!-- Escape and Back close dialogs from the keyboard; the scrim is the pointer's way. -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="scrim" class:menuscrim={clear} inert={!top} onclick={() => app.close(layer)} out:lift|global={{ look }}></div>
<div
  class="dialog {kind}"
  class:own={moves(look)}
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
  onscrollcapture={scrolled}
  ontouchstart={touched}
  ontouchend={letGo}
  ontouchcancel={() => (pushed = null)}
  use:sheet={{ enabled: () => look === 'sheet' && top, close: () => app.close(layer), pager }}
  in:arrive|global={{ look, from }}
  out:depart|global={{ look, from }}
  onoutrostart={(e) => {
    // What opens in its place may have the same name.
    e.currentTarget.removeAttribute('id');
    e.currentTarget.removeAttribute('data-layer');
  }}
>
  {#if look === 'sheet'}<div class="grab" aria-hidden="true"></div>{/if}
  {@render children()}
</div>
