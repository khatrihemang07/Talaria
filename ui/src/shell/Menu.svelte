<script lang="ts">
  import Icon from '../lib/design/Icon.svelte';
  import { type Layer, useApp } from './store.svelte';
  import Dialog from './Dialog.svelte';
  import Toasts from './Toasts.svelte';

  let { layer }: { layer: Extract<Layer, { kind: 'menu' }> } = $props();
  const app = useApp();
  const under = $derived(
    app.mode !== 'phone' && layer.anchor
      ? `right:${window.innerWidth - layer.anchor.right}px;top:${layer.anchor.bottom + 6}px`
      : undefined,
  );
</script>

<Dialog {layer} kind="menu" label={layer.label} clear={app.mode !== 'phone'} style={under} initial="[role='menuitem']">
  <div role="menu" aria-label={layer.label}>
    {#each layer.rows as row (row.label)}
      <button
        type="button"
        class="nav"
        role="menuitem"
        onclick={() => {
          app.close(layer);
          row.run();
        }}
      >
        <Icon name={row.icon} /><span class="lbl">{row.label}</span>
      </button>
    {/each}
  </div>
  {#if app.toastSheet === 'menu'}<Toasts inline />{/if}
</Dialog>
