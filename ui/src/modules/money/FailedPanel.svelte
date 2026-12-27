<!-- Every file that could not be added, in a dialog, gone with the last of them. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import type { PanelHost } from '../../lib/modules/types';
  import { useApp } from '../../shell/store.svelte';
  import type { MoneyData } from './adapter';
  import FailedList from './FailedList.svelte';
  import { plural } from './format';
  import { uploadsOf } from './uploads.svelte';

  let { host }: { host: PanelHost } = $props();
  const app = useApp();
  const count = $derived(
    uploadsOf(app).refused.length + (host.data<MoneyData>().overview?.reading.failed.length ?? 0),
  );
  $effect(() => {
    if (!count) host.close();
  });
</script>

<header class="mh">
  <b>Files that could not be added</b>
  <span class="pos" aria-live="polite">{plural(count, 'file')}</span>
  <button type="button" class="ibtn" aria-label="Close" data-first onclick={() => host.close()}><Icon name="close" /></button>
</header>
<div class="tx-failedbox"><FailedList {host} /></div>
