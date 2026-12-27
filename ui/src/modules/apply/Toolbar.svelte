<!-- Search, grouping (or the phone's one sheet) and a way back to everything. -->
<script lang="ts">
  import { untrack } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import Segmented from '../../lib/design/Segmented.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import SortSheet from './SortSheet.svelte';
  import { type ApplyView, DEFAULT_VIEW, filtered } from './view';
  import { GROUPS } from './words';

  let { host, view, cards }: { host: ScreenHost; view: ApplyView; cards: boolean } = $props();

  /** How long typing rests before the engine is asked. */
  const REST = 250;
  let typed = $state(untrack(() => view.search));
  let timer: ReturnType<typeof setTimeout> | undefined;
  // Cleared from elsewhere, the box is too.
  $effect(() => {
    const asked = view.search;
    untrack(() => {
      if (!timer) typed = asked;
    });
  });
  $effect(() => () => clearTimeout(timer));

  function search(text: string) {
    typed = text;
    clearTimeout(timer);
    timer = setTimeout(() => {
      timer = undefined;
      host.setView({ search: text });
    }, REST);
  }
  function clear() {
    clearTimeout(timer);
    timer = undefined;
    typed = '';
    const { group, week } = view;
    host.setView({ ...DEFAULT_VIEW, group, week });
  }
</script>

<div class="toolbar">
  <label class="searchbox">
    <Icon name="search" />
    <input class="field" type="search" placeholder="Search jobs" aria-label="Search jobs" value={typed} oninput={(e) => search(e.currentTarget.value)} />
  </label>
  {#if cards}
    <button type="button" class="ibtn sift" aria-label={view.filters.length ? `Sort and filter, ${view.filters.length} on` : 'Sort and filter'} aria-haspopup="dialog" onclick={() => host.panel({ label: 'Sort and filter', kind: 'modal', component: SortSheet })}>
      <Icon name="sift" />{#if view.filters.length}<span class="fn">{view.filters.length}</span>{/if}
    </button>
  {:else}
    <div class="groupby">
      <span class="sub">Group</span>
      <Segmented label="Group" options={GROUPS} value={view.group} onchange={(group) => host.setView({ group, folded: {} })} />
    </div>
  {/if}
  {#if filtered(view)}
    <button type="button" class="btn plain clearf" onclick={clear}>Clear filters</button>
  {/if}
</div>
