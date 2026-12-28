<!-- What is changing over time. Its last part is what goes out every month. -->
<script lang="ts">
  import { tick } from 'svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import type { MoneyData } from './adapter';
  import { EVERY } from './go';
  import Monthly from './Monthly.svelte';

  let { host, wide }: { host: ScreenHost; wide: boolean } = $props();
  const data = $derived(host.data<MoneyData>());

  let heading = $state<HTMLElement>();
  // Opened at Every month, once what repeats is there to be scrolled to.
  $effect(() => {
    if (!data.monthly || !host.draft(EVERY)) return;
    void tick().then(() => {
      host.setDraft(EVERY, undefined);
      heading?.scrollIntoView?.({ block: 'start' });
      heading?.focus({ preventScroll: true });
    });
  });
</script>

<div class="tx-analysis">
  <!-- What changes over a period goes here, above Every month. -->
  <section class="tx-every" aria-labelledby="tx-every">
    <h2 id="tx-every" tabindex="-1" bind:this={heading}>Every month</h2>
    <Monthly {host} {wide} />
  </section>
</div>
