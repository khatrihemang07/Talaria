<!-- What applications cost in AI, on the usage page. Nothing where there is nothing to say. -->
<script lang="ts">
  import { untrack } from 'svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import { queries } from './adapter';
  import type { ApplyCosts } from './types';
  import { COLUMNS_KEY, list } from './view';
  import { money } from './words';

  let { host, period, read, open }: { host: ScreenHost; period: 'month' | 'all'; read: unknown; open: () => void } =
    $props();

  let got = $state.raw<{ period: string; costs: ApplyCosts } | null>(null);
  /** The newest question asked; an older one's answer is dropped. */
  let turn = 0;
  $effect(() => {
    void read;
    const asked = ++turn;
    const of = period;
    // Asked again for the period or a new reading, not for what asking looks at.
    untrack(() => queries.costs(host.query, of)).then(
      (costs) => {
        if (asked === turn) got = { period: of, costs };
      },
      // The page stands without it.
      () => {
        if (asked === turn) got = null;
      },
    );
  });
  const costs = $derived(got?.period === period ? got.costs : null);

  /** The list, everything in it, the dearest at the top and the cost in sight. */
  function show() {
    host.setView({ sort: { by: 'cost', down: true }, group: 'none', stage: null, day: null, search: '', filters: [] });
    const columns = list(host.draft(COLUMNS_KEY));
    if (!columns.includes('cost')) host.setDraft(COLUMNS_KEY, [...columns, 'cost'].join('\n'));
    open();
  }
</script>

{#if costs && costs.sent + costs.unsent}
  <div class="group" role="group" aria-label="Applications">
    <h3>Applications</h3>
    <!-- A phone's card pads what is directly in it, so the rows are in one block. -->
    <div>
      {#if costs.sent}
        {@render figure('Average for one sent', `${costs.sent} sent`, (costs.sentUsd ?? 0) / costs.sent)}
      {/if}
      {#if costs.unsent}{@render figure(`On ${costs.unsent} not sent`, '', costs.unsentUsd ?? 0)}{/if}
    </div>
    <!-- One is counted whole, so a month's may come to more than the month's total. -->
    <p class="sub said">{period === 'month' ? 'Each counts in full, with what it cost in earlier months.' : 'This is part of the total above.'}</p>
    <div class="add"><button type="button" class="btn" onclick={show}>Show them, dearest first</button></div>
  </div>
{/if}

{#snippet figure(name: string, help: string, usd: number)}
  <div class="set">
    <span class="l"><b>{name}</b>{#if help}<small>{help}</small>{/if}</span>
    <span class="num">{money(usd)}</span>
  </div>
{/snippet}
