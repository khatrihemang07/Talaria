<!-- A quiet word that Mail found senders, until they have been seen or the word is dismissed. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import { plural } from './format';
  import { see, seen } from './seen.svelte';

  let { count, host }: { count: number; host: ScreenHost } = $props();
</script>

{#if count > seen()}
  <div class="tx-strip tx-senders surface">
    <span class="grow">Mail has statements from {plural(count, 'sender')}.</span>
    <button type="button" class="btn" onclick={() => host.openSettings('mail')}>Choose senders</button>
    <button type="button" class="ibtn" aria-label="Dismiss: statements from Mail" onclick={() => see(count)}><Icon name="close" /></button>
  </div>
{/if}
