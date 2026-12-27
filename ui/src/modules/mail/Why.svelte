<!-- Why not: a reason from the list, or one's own words. Talaria keeps it. -->
<script lang="ts">
  import { onMount } from 'svelte';
  import type { ScreenHost } from '../../lib/modules/types';

  let { host, drop, cancel }: { host: ScreenHost; drop: (reason: string) => void; cancel: () => void } = $props();
  const REASONS = ['Not interested', 'No time', 'Already handled elsewhere', 'Not real'];
  let why = $state('');
  let field = $state<HTMLInputElement>();
  onMount(() => {
    if (!host.phone) field?.focus({ preventScroll: true });
  });
</script>

<form
  class="f-drop"
  onsubmit={(e) => {
    e.preventDefault();
    drop(why.trim());
  }}
>
  <b>Why not? Talaria keeps the reason.</b>
  <div class="f-reasons">
    {#each REASONS as reason (reason)}
      <button type="button" class="f-verb" disabled={host.off} onclick={() => drop(reason)}>{reason}</button>
    {/each}
  </div>
  <div class="f-askline">
    <input bind:this={field} bind:value={why} class="f-input boxed" type="text" aria-label="Why, if you like" placeholder="Why, if you like" autocomplete="off" />
    <button type="submit" class="f-verb strong" disabled={host.off}>Not doing it</button>
    <button type="button" class="f-quiet" onclick={cancel}>Cancel</button>
  </div>
</form>
