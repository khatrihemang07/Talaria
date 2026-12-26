<script lang="ts">
  import { useApp } from './store.svelte';

  let { sidebar = 0, inline = false }: { sidebar?: number; inline?: boolean } = $props();
  const app = useApp();
  const toast = $derived(app.toasts.current);
</script>

<div class="toasts" class:inline style="--sw:{sidebar}px" role="status" aria-live="polite">
  {#if toast}
    {#key toast.id}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="toast" onfocusin={() => app.toasts.pause()} onfocusout={() => app.toasts.hold()}>
        <span>{toast.message}</span>
        {#if toast.undo}
          {@const undo = toast.undo}
          <button type="button" onclick={undo}>Undo</button>
        {/if}
      </div>
    {/key}
  {/if}
</div>
