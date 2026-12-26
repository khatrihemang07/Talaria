<script lang="ts">
  import { type Layer, useApp } from './store.svelte';
  import Dialog from './Dialog.svelte';
  import KeyRows from './KeyRows.svelte';

  let { layer }: { layer: Layer } = $props();
  const app = useApp();
</script>

<Dialog {layer} kind="confirm" label="Keyboard shortcuts">
  <h2>Keyboard shortcuts</h2>
  <div><KeyRows /></div>
  <div class="actions">
    <button type="button" class="btn" data-first onclick={() => app.close(layer)}>Done</button>
  </div>
</Dialog>
