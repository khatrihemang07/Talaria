<!-- The phone's one sheet: the same grouping, sorts and filters as the headings give. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import Segmented from '../../lib/design/Segmented.svelte';
  import type { PanelHost } from '../../lib/modules/types';
  import type { ApplyData } from './adapter';
  import ColumnFilter from './ColumnFilter.svelte';
  import type { ApplyColumn } from './types';
  import { COLUMNS, DEFAULT_VIEW, isFiltered, viewOf } from './view';
  import { GROUPS } from './words';

  let { host }: { host: PanelHost } = $props();
  const view = $derived(viewOf(host.view()));
  const matched = $derived(host.data<ApplyData>().list?.matched ?? 0);
  const sort = $derived(view.sort ? `${view.sort.by}:${view.sort.down ? 1 : 0}` : '');
  /** Each filter is read only once unfolded. */
  let open = $state<Record<string, boolean>>({});
  let more = $state(false);
  const SHOWN: ApplyColumn[] = ['job', 'state', 'added', 'updated'];
  const FIRST = COLUMNS.filter((c) => SHOWN.includes(c.id));
  const rest = COLUMNS.filter((c) => !SHOWN.includes(c.id));

  const OWN = 'Each group’s own order';
  const chosen = $derived(view.sort ? COLUMNS.find((c) => c.id === view.sort!.by) : undefined);
  const words = $derived(chosen ? `${chosen.label}, ${chosen.order[view.sort!.down ? 1 : 0]}` : OWN);

  function sorted(value: string) {
    const [by, down] = value.split(':');
    host.setView({ sort: by ? { by: by as ApplyColumn, down: down === '1' } : null });
  }
</script>

{#snippet fold(c: (typeof COLUMNS)[number])}
  <details ontoggle={(e) => (open = { ...open, [c.id]: e.currentTarget.open })}>
    <summary><span>{c.id === 'job' ? 'Company' : c.label}</span>{#if isFiltered(view.filters, c.id)}<span class="on">On</span>{/if}</summary>
    {#if open[c.id]}<ColumnFilter {host} column={c.id} />{/if}
  </details>
{/snippet}

<header class="mh">
  <b>Sort and filter</b><span class="pos"></span>
  <button type="button" class="ibtn" aria-label="Close" onclick={() => host.close()}><Icon name="close" /></button>
</header>
<div class="mbody">
  <div class="mc">
    <div class="groupby"><span class="sub">Group</span><Segmented label="Group" options={GROUPS} value={view.group} onchange={(group) => host.setView({ group, folded: {} })} /></div>
    <label class="fsel">
      <span class="label">Sort</span>
      <!-- A select cuts its words; what is chosen is written over it, where it wraps. -->
      <span class="over-select">
        <span class="field" aria-hidden="true"><span class="grow">{words}</span><Icon name="down" /></span>
        <select aria-label="Sort" value={sort} onchange={(e) => sorted(e.currentTarget.value)}>
          <option value="">{OWN}</option>
          {#each COLUMNS as c (c.id)}
            {#each c.order as way, i (way)}<option value="{c.id}:{i}">{c.label}, {way}</option>{/each}
          {/each}
        </select>
      </span>
    </label>
    <div class="folds">
      {#each FIRST as c (c.id)}{@render fold(c)}{/each}
      <details bind:open={more}>
        <summary><span>More filters</span>{#if rest.some((c) => isFiltered(view.filters, c.id))}<span class="on">On</span>{/if}</summary>
        {#if more}<div class="morefolds">{#each rest as c (c.id)}{@render fold(c)}{/each}</div>{/if}
      </details>
    </div>
  </div>
</div>
<footer class="mf">
  <button type="button" class="btn primary" onclick={() => host.close()}>Show {matched === 1 ? '1 job' : `${matched} jobs`}</button>
  <button type="button" class="btn" onclick={() => host.setView({ ...DEFAULT_VIEW, group: view.group, week: view.week })}>Clear filters</button>
</footer>
