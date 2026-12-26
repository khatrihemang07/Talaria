<script lang="ts">
  import { useApp } from './store.svelte';

  const app = useApp();
</script>

{#if app.error}
  <div class="empty" role="alert">
    {#if app.error.code === 'unreachable' && app.isCompanion}
      <h2>Your Mac is not answering</h2>
      {#if app.device.platform === 'web'}
        <p>A browser keeps no saved copy, so there is nothing to show until it answers. Check that it is awake, that Talaria is open on it and that Tailscale is on.</p>
      {:else}
        <p>Nothing has been saved on this device yet, so there is nothing to show until it answers.</p>
      {/if}
    {:else if app.error.code === 'unreachable'}
      <h2>Could not reach the engine</h2>
      <p>Your data stays on the engine, so there is nothing to show until it answers. Check that it is awake and on this network.</p>
    {:else}
      <h2>Something went wrong</h2>
      <p>{app.error.message}</p>
    {/if}
    <button type="button" class="btn primary" onclick={() => app.retry()}>{app.isCompanion ? 'Try again' : 'Retry'}</button>
  </div>
{:else if app.slow}
  <div role="status" aria-label="Loading">
    {#each [62, 48, 55, 40, 58] as w (w)}
      <div class="skel" aria-hidden="true"><i></i><i style="width:{w}%"></i></div>
    {/each}
    <p class="quiet">Reaching your engine</p>
  </div>
{/if}
