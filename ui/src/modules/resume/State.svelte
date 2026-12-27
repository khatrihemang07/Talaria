<!-- Why an item's own details are not here. -->
<script lang="ts">
  import type { ItemRead } from '../../lib/modules/types';
  let { read, gone }: { read: ItemRead; gone: string } = $props();
</script>

{#if read.state === 'missing'}
  <p>{gone}</p>
{:else if read.state === 'offline'}
  <p class="sub" role="status">That is not in the saved copy.</p>
{:else if read.state === 'failed'}
  <p class="err" role="alert">{read.reason}</p>
{:else}
  <p class="sub" role="status">Reading</p>
{/if}
