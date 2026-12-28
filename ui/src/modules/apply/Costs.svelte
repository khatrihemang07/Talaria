<!-- A job's AI cost, and what it went on. -->
<script lang="ts">
  import type { ApplyCost, ApplyCostOn } from './types';
  import { money } from './words';

  let { costs, total }: { costs: ApplyCost[]; total: number | null } = $props();

  const ON: Record<ApplyCostOn, string> = {
    reading: 'Reading the posting',
    resume: 'Resume',
    filling: 'Filling the form',
    messages: 'Your messages',
    unsplit: 'Not split',
  };
</script>

{#if total !== null}<span class="num">{money(total)}</span>{/if}
<ul class="aicosts" aria-label="AI cost by what it was for">
  {#each costs as c (c.on)}
    <li>
      <span>{ON[c.on]}</span>
      <span>{c.usd === null ? 'Not known' : money(c.usd)}</span>
      {#if c.again}
        <!-- Sums of fractions of a cent may differ in their last places. -->
        <small>{c.usd !== null && c.again >= c.usd - 1e-9 ? 'all' : `of which ${money(c.again).replace('Under', 'under')}`} on later attempts</small>
      {/if}
    </li>
  {/each}
</ul>
