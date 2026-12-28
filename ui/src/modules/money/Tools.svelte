<!-- In the header: the four places, search, settings and adding files. -->
<script lang="ts">
  import { tick } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import Segmented from '../../lib/design/Segmented.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import { useApp } from '../../shell/store.svelte';
  import { addFiles } from './uploads.svelte';
  import { PLACES, type Place, viewOf } from './view';

  let { host }: { host: ScreenHost } = $props();
  const app = useApp();
  const view = $derived(viewOf(host.view()));
  let chooser = $state<HTMLInputElement>();
  let tools = $state<HTMLElement>();
  // Where the four do not fit one row, the one shown is scrolled into sight.
  $effect(() => {
    void view.place;
    void tick().then(() =>
      tools
        ?.querySelector('[aria-checked="true"]')
        ?.scrollIntoView?.({ block: 'nearest', inline: 'nearest' }),
    );
  });

  function chosen(input: HTMLInputElement) {
    const files = [...(input.files ?? [])];
    input.value = '';
    if (files.length) void addFiles(app, files);
  }
</script>

<div class="tx-tools" bind:this={tools}>
  <Segmented label="Transactions" extra="tx-places" options={PLACES} value={view.place} onchange={(place) => host.setView({ place: place as Place, from: undefined })} />
  <button type="button" class="ibtn gear" aria-label="Accounts, statements and categories" title="Accounts, statements and categories" onclick={() => host.openSettings()}>
    <Icon name="gear" />
  </button>
  {#if !host.phone}
    <button type="button" class="ibtn new" id="newbtn" aria-label="Add statements" disabled={host.off} onclick={() => chooser?.click()}>
      <Icon name="plus" /><span>Add</span>
    </button>
    <input class="sr" type="file" multiple accept=".pdf,.xls,.xlsx,.csv" tabindex="-1" aria-label="Statement files" bind:this={chooser} onchange={(e) => chosen(e.currentTarget)} />
  {/if}
</div>
