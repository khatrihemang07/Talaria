<!-- A dialog a module draws itself: a menu under its button, or a dialog that is a sheet on a phone. -->
<script lang="ts">
  import { tick } from 'svelte';
  import Dialog from './Dialog.svelte';
  import { screenHost } from './screen-host';
  import type { Pager } from './sheet';
  import { type Layer, useApp } from './store.svelte';
  import Toasts from './Toasts.svelte';

  let { layer }: { layer: Extract<Layer, { kind: 'panel' }> } = $props();
  const app = useApp();
  const spec = $derived(layer.spec);
  const menu = $derived(spec.kind === 'menu');
  let pager = $state.raw<Pager>();
  // Set on the host itself: a spread would read the getters once and lose what changes.
  const host = $derived(
    Object.assign(screenHost(app, layer.module), {
      close: () => app.close(layer),
      pages: (next: Pager | undefined) => {
        pager = next;
      },
      // What Back does inside this dialog, not on the screen under it.
      backStep: (step: (() => boolean) | null) => {
        layer.stepBack = step ?? undefined;
      },
    }),
  );

  let element = $state<HTMLElement>();
  /** Under its button, and kept on screen. */
  const at = $derived.by(() => {
    if (!menu || app.mode === 'phone' || !layer.anchor) return undefined;
    const { left, bottom } = layer.anchor;
    const width = spec.width ?? 288;
    const x = Math.max(8, Math.min(left, window.innerWidth - width - 8));
    const y = Math.min(bottom + 6, Math.max(8, window.innerHeight - 420));
    const wide = spec.width ? `;width:${spec.width}px` : '';
    return `left:${x}px;top:${y}px${wide};max-height:${window.innerHeight - y - 8}px`;
  });
  // What had the focus may go as what is shown changes: it stays in the dialog.
  $effect(() => {
    void app.data[layer.module];
    void tick().then(() => {
      if (element?.isConnected && !element.inert && document.activeElement === document.body)
        element.focus({ preventScroll: true });
    });
  });
</script>

<Dialog {layer} kind={menu ? 'menu pop' : spec.kind === 'drawer' ? 'drawer' : `modal appdialog${spec.kind === 'wide' ? ' wide' : ''}`} label={spec.label} clear={menu && app.mode !== 'phone'} style={at} initial="[data-first]" {pager} bind:element>
  {@const Body = spec.component}
  <Body {...spec.props} {host} />
  {#if app.toastSheet === 'panel' && app.top?.id === layer.id}<Toasts inline />{/if}
</Dialog>
