<!-- An item's full page. The header, with Back, is the shell's. -->
<script lang="ts">
  import { untrack } from 'svelte';
  import type { ItemRef } from '../lib/client/bindings';
  import { keyOf } from './modal-controller.svelte';
  import { useApp } from './store.svelte';

  let { ref }: { ref: ItemRef } = $props();
  const app = useApp();
  const key = untrack(() => keyOf(ref));
  const host = app.modal.host(() => key);
  const page = $derived(app.ui(ref.module)?.page);
  const read = $derived(app.reads.get(key) ?? { state: 'loading' as const });

  // An open dialog reads for itself; once it has gone the page reads again.
  $effect(() => {
    if (!app.modal.queue) app.reads.want(key, []);
  });
  // Removed while shown: there is nothing left to stand on.
  $effect(() => {
    if (read.state === 'missing') void app.leavePage();
  });
</script>

{#if page}
  {@const Page = page.component}
  <Page id={ref.id} {read} {host} />
{/if}
