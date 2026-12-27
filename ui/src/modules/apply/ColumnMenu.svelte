<!-- A heading's menu: the two ways to sort by it, and its filter. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import type { PanelHost } from '../../lib/modules/types';
  import ColumnFilter from './ColumnFilter.svelte';
  import type { ApplyColumn } from './types';
  import { columnOf, filterOf, viewOf, withFilter } from './view';

  let { host, column }: { host: PanelHost; column: ApplyColumn } = $props();
  const c = $derived(columnOf(column));
  const view = $derived(viewOf(host.view()));
  const sorted = $derived(view.sort?.by === column ? view.sort : null);
  const on = $derived(view.filters.includes(filterOf(view.filters, column)));
</script>

<div class="popbody">
  <div class="sorts" role="group" aria-label="Sort">
    {#each c.order as words, i (words)}
      {@const down = i === 1}
      {@const chosen = !!sorted && sorted.down === down}
      <button type="button" class="opt" aria-pressed={chosen} data-first={i === 0 || undefined} onclick={() => host.setView({ sort: chosen ? null : { by: column, down } })}>
        <span>{words}</span>{#if chosen}<Icon name="check" />{/if}
      </button>
    {/each}
  </div>
  <div class="fpart">
    <h3>Filter</h3>
    <ColumnFilter {host} {column} />
  </div>
  <div class="actions">
    <button type="button" class="btn primary" onclick={() => host.close()}>Done</button>
    {#if on}<button type="button" class="btn plain" onclick={() => host.setView({ filters: withFilter(view.filters, column, { values: [], from: null, to: null, text: null }) })}>Clear this filter</button>{/if}
  </div>
</div>
