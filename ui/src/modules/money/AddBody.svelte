<!-- Choosing the files to add. On a Mac they can also be dropped on the window. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import type { BodyHost } from '../../lib/modules/types';
  import { useApp } from '../../shell/store.svelte';
  import { addFiles } from './uploads.svelte';

  let { host }: { host: BodyHost } = $props();
  const app = useApp();
  let chooser = $state<HTMLInputElement>();

  function chosen(input: HTMLInputElement) {
    const files = [...(input.files ?? [])];
    input.value = '';
    if (!files.length) return;
    void addFiles(app, files);
    // The screen says how it goes.
    host.run({ label: '', close: true });
    if (app.screen !== 'money') void app.go('money');
  }
</script>

<div class="tx-add">
  <p>Bank and card statements as PDF, XLS, XLSX or CSV, up to 20 MB each. Several at once is fine. PhonePe's export adds its payments and the full names.</p>
  <button type="button" class="btn primary" data-first disabled={host.off} onclick={() => chooser?.click()}><Icon name="plus" />Choose files</button>
  <input class="sr" type="file" multiple accept=".pdf,.xls,.xlsx,.csv" tabindex="-1" aria-label="Statement files" bind:this={chooser} onchange={(e) => chosen(e.currentTarget)} />
  {#if app.mac && !host.screen.phone}<p class="sub">Or drop them on the window.</p>{/if}
</div>
