<!-- The one large fact. A code is offered to be copied, and only while the mail is at hand. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import type { Item } from './adapter';
  import type { Screen } from './view.svelte';

  let { screen, item, needs }: { screen: Screen; item: Item; needs: boolean } = $props();
  const big = $derived(item.big!);
  const code = $derived(item.code && big.big === item.code);
</script>

<div class="f-big {big.tone}" class:needs>
  <span>{big.over}</span>
  {#if code}
    {#if !screen.host.off}
      <b>{big.big}</b>
      <button type="button" class="f-verb" onclick={() => void screen.copy(item.code!)}><Icon name="copy" /><span>Copy code</span></button>
    {/if}
  {:else}
    <b class:long={big.big.length > 14}>{big.big}</b>
    {#if big.under}<small>{big.under}</small>{/if}
  {/if}
</div>
