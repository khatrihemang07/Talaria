<script lang="ts">
  import { type Layer, useApp } from './store.svelte';
  import Dialog from './Dialog.svelte';

  let { layer }: { layer: Extract<Layer, { kind: 'confirm' }> } = $props();
  const app = useApp();
</script>

<Dialog {layer} kind="confirm" label={layer.title}>
  <h2>{layer.title}</h2>
  <p>{layer.text}</p>
  <div class="actions">
    <button type="button" class="btn" data-first onclick={() => app.close(layer)}>Cancel</button>
    <button
      type="button"
      class="btn danger"
      onclick={() => {
        app.close(layer);
        layer.run();
      }}
    >
      {layer.yes}
    </button>
  </div>
</Dialog>
