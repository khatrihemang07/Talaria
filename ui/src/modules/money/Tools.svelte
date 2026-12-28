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
  function inSight() {
    const row = tools?.querySelector<HTMLElement>('.tx-places');
    const on = row?.querySelector<HTMLElement>('[aria-checked="true"]');
    if (!row || !on) return;
    // The row alone moves sideways: scrolling into view would move the page under it too.
    const [around, at] = [row.getBoundingClientRect(), on.getBoundingClientRect()];
    row.scrollLeft += Math.min(0, at.left - around.left) + Math.max(0, at.right - around.right);
  }
  // Where the four do not fit one row, the one shown is scrolled into sight.
  $effect(() => {
    void view.place;
    void tick().then(inSight);
  });
  // And again when the row or its words change size, as with the system's text size.
  $effect(() => {
    const row = tools?.querySelector<HTMLElement>('.tx-places');
    if (!row || typeof ResizeObserver === 'undefined') return;
    const sizes = new ResizeObserver(inSight);
    sizes.observe(row);
    for (const word of row.children) sizes.observe(word);
    return () => sizes.disconnect();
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
