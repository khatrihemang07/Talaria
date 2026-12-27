<!-- Which further columns the table has. None at first. -->
<script lang="ts">
  import type { PanelHost } from '../../lib/modules/types';
  import { COLUMNS, COLUMNS_KEY, list, viewOf, withFilter } from './view';
  import type { ApplyColumn } from './types';

  let { host }: { host: PanelHost } = $props();
  const added = $derived(list(host.draft(COLUMNS_KEY)));

  function toggle(id: ApplyColumn, on: boolean) {
    const next = on ? [...added, id] : added.filter((a) => a !== id);
    host.setDraft(COLUMNS_KEY, next.join('\n') || undefined);
    if (on) return;
    // A column that goes takes its sort and filter with it, so nothing hidden narrows the list.
    const view = viewOf(host.view());
    const filters = withFilter(view.filters, id, { values: [], from: null, to: null, text: null });
    const sort = view.sort?.by === id ? null : view.sort;
    if (filters.length !== view.filters.length || sort !== view.sort) host.setView({ filters, sort });
  }
</script>

<div class="popbody">
  <h3>More columns</h3>
  <div class="opts">
    {#each COLUMNS.filter((c) => c.extra) as c (c.id)}
      <label class="check2"><input type="checkbox" checked={added.includes(c.id)} onchange={(e) => toggle(c.id, e.currentTarget.checked)} /><span class="grow">{c.label}</span></label>
    {/each}
  </div>
</div>
