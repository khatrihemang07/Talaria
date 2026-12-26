<script lang="ts">
  import { money } from '../format';
  import type { MoneyData } from './adapter';

  let { data }: { data: MoneyData } = $props();
  const left = $derived(data.limit - data.spent);
  const share = $derived(data.limit > 0 ? Math.min(100, (data.spent / data.limit) * 100) : 0);
</script>

<div class="budget">
  <div>
    <b class="big">{money(data.spent)}</b>
    <span class="sub">of {money(data.limit)}, {left >= 0 ? `${money(left)} left` : `${money(-left)} over`}</span>
    <div class="meter" role="meter" aria-label="Budget used" aria-valuemin="0" aria-valuemax={data.limit} aria-valuenow={data.spent}>
      <i style="width:{share}%"></i>
    </div>
  </div>
  <div class="cats">
    {#each data.categories as c (c.name)}
      <div><span class="sub">{c.name}</span><b>{money(c.total)}</b></div>
    {/each}
  </div>
</div>
