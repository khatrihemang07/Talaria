<!-- The phone's one sheet: the same grouping, sorts and filters as the headings give. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import Segmented from '../../lib/design/Segmented.svelte';
  import type { PanelHost } from '../../lib/modules/types';
  import type { ApplyData } from './adapter';
  import ColumnFilter from './ColumnFilter.svelte';
  import type { ApplyColumn } from './types';
  import { COLUMNS, DEFAULT_VIEW, filterOf, viewOf } from './view';
  import { GROUPS } from './words';

  let { host }: { host: PanelHost } = $props();
  const view = $derived(viewOf(host.view()));
  const matched = $derived(host.data<ApplyData>().list?.matched ?? 0);
  const sort = $derived(view.sort ? `${view.sort.by}:${view.sort.down ? 1 : 0}` : '');
  /** Each filter is read only once unfolded. */
  let open = $state<Record<string, boolean>>({});

  function sorted(value: string) {
    const [by, down] = value.split(':');
    host.setView({ sort: by ? { by: by as ApplyColumn, down: down === '1' } : null });
  }
</script>

<header class="mh">
  <b>Sort and filter</b><span class="pos"></span>
  <button type="button" class="ibtn" aria-label="Close" onclick={() => host.close()}><Icon name="close" /></button>
</header>
<div class="mbody">
  <div class="mc">
    <div class="groupby"><span class="sub">Group</span><Segmented label="Group" options={GROUPS} value={view.group} onchange={(group) => host.setView({ group, folded: {} })} /></div>
    <label class="fsel">
      <span class="label">Sort</span>
      <select class="field" value={sort} onchange={(e) => sorted(e.currentTarget.value)}>
        <option value="">Each group’s own order</option>
        {#each COLUMNS as c (c.id)}
          {#each c.order as words, i (words)}<option value="{c.id}:{i}">{c.label}, {words}</option>{/each}
        {/each}
      </select>
    </label>
    <div class="folds">
      {#each COLUMNS as c (c.id)}
        {@const on = view.filters.includes(filterOf(view.filters, c.id))}
        <details ontoggle={(e) => (open = { ...open, [c.id]: e.currentTarget.open })}>
          <summary><span>{c.label}</span>{#if on}<span class="on">On</span>{/if}</summary>
          {#if open[c.id]}<ColumnFilter {host} column={c.id} />{/if}
        </details>
      {/each}
    </div>
  </div>
</div>
<footer class="mf">
  <button type="button" class="btn primary" onclick={() => host.close()}>Show {matched === 1 ? '1 job' : `${matched} jobs`}</button>
  <button type="button" class="btn" onclick={() => host.setView({ ...DEFAULT_VIEW, group: view.group, week: view.week })}>Clear filters</button>
</footer>
