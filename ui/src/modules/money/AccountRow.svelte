<!-- One account or group on Accounts. Pressing it opens its page; a group also unfolds. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import { figure, gaps, holds, KIND_ICON, since, SPARK, sparkLines } from './accounts-words';
  import Est from './Est.svelte';
  import { owedSaid, spoken } from './format';
  import type { MoneyHolding } from './types';

  let {
    holding: h,
    today,
    open,
    unfolded = false,
    unfold,
  }: {
    holding: MoneyHolding;
    today: string;
    open: (id: string) => void;
    unfolded?: boolean;
    unfold: () => void;
  } = $props();

  const under = $derived(holds(h));
  const old = $derived(since(h, today));
  const missing = $derived(gaps(h));
  const lines = $derived(sparkLines(h.course));
  const said = $derived(
    [h.name, under.replace('··', 'ending'), h.balance ? spoken(owedSaid(h.balance)) : 'no amount known', old, missing.length ? 'statements missing' : '']
      .filter(Boolean)
      .join(', '),
  );
</script>

<div class="tx-accrow" class:grouped={h.group}>
  <button type="button" class="tx-brow" data-at="acc-{h.id}" aria-label="{said}. Open" onclick={() => open(h.id)}>
    <span class="tx-btile" class:stone={h.kind !== 'bank'} aria-hidden="true"><Icon name={KIND_ICON[h.kind]} /></span>
    <span class="who">
      <b>{h.name}</b>
      {#if under}<small>{under}</small>{/if}
      {#if missing.length}<small class="tx-missing"><Icon name="warn" />Statements missing</small>{/if}
    </span>
    <svg class="tx-spark" class:stone={h.kind !== 'bank'} viewBox="0 0 {SPARK.width} {SPARK.height}" aria-hidden="true">
      {#each lines as line, i (i)}<path d={line.d} />{/each}
    </svg>
    <span class="amt">
      <b><Est said={h.balance ? figure(h.balance) : 'Not known'} /></b>
      {#if old}<small>{old}</small>{/if}
    </span>
    {#if !h.group}<span class="chev" aria-hidden="true"><Icon name="chevron" /></span>{/if}
  </button>
  {#if h.group}
    <button type="button" class="tx-unfold" aria-expanded={unfolded} aria-label="Accounts in {h.name}" onclick={unfold}>
      <Icon name={unfolded ? 'up' : 'down'} />
    </button>
  {/if}
</div>
