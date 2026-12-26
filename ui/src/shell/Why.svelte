<script lang="ts">
  import Dialog from './Dialog.svelte';
  import { type Layer, useApp } from './store.svelte';

  let { layer }: { layer: Layer } = $props();
  const app = useApp();
  const web = $derived(app.device.platform === 'web');
  const reasons = $derived([
    'The Mac is asleep. Wake it.',
    'Talaria is not open on the Mac.',
    web
      ? 'Tailscale is off on this device or the Mac.'
      : `You are away from home and Tailscale is off on this ${app.noun} or the Mac.`,
  ]);
</script>

<Dialog {layer} kind="confirm" label="Your Mac is not answering">
  <h2>Your Mac is not answering</h2>
  <p>This device tried {web ? 'the Tailscale address' : 'Wi-Fi and Tailscale'}. It cannot tell which of these it is:</p>
  <ul class="facts reasons">
    {#each reasons as reason (reason)}<li><span>{reason}</span></li>{/each}
  </ul>
  <div class="actions">
    <button type="button" class="btn" data-first onclick={() => app.close(layer)}>Close</button>
    <button
      type="button"
      class="btn primary"
      onclick={() => {
        app.close(layer);
        app.tryAgain();
      }}
    >
      Try again
    </button>
  </div>
</Dialog>
