<!-- What AI has been used for and what it cost: totals by module and purpose, then each request. -->
<script lang="ts">
  import type { Attachment } from 'svelte/attachments';
  import type { AiRequestRow, AiTotals } from '../lib/client/bindings';
  import Segmented from '../lib/design/Segmented.svelte';
  import { SETTING } from '../shell/setting-names';
  import { useApp } from '../shell/store.svelte';
  import {
    duration,
    fateSaid,
    money,
    outcomeSaid,
    requestCounts,
    spent,
    tokens,
    when,
  } from './ai-usage';
  import Row from './Row.svelte';

  let { mark }: { mark: Attachment<HTMLElement> } = $props();

  const app = useApp();
  const ai = app.ai;
  const usage = $derived(ai.usage);
  const PERIODS = [
    { value: 'month', label: 'This month' },
    { value: 'all', label: 'All time' },
  ];

  const came = (total: AiTotals, seconds: number | null = null) =>
    [
      requestCounts(total),
      tokens(total.tokensIn, total.tokensOut),
      spent(total),
      seconds === null ? '' : `typically ${duration(seconds)}`,
    ]
      .filter(Boolean)
      .join(' · ');

  function said(r: AiRequestRow): string {
    const unknown = r.tokensIn === null && r.tokensOut === null && r.usd === null;
    const cost = [
      unknown ? 'Tokens and cost not reported' : tokens(r.tokensIn, r.tokensOut),
      unknown ? '' : r.usd === null ? 'cost not reported' : money(r.usd),
      r.seconds === null || r.outcome !== 'done' ? '' : duration(r.seconds),
    ]
      .filter(Boolean)
      .join(', ');
    const how = `${when(r.at, app.now.date)}, ${[r.connection, r.model].filter(Boolean).join(', ')}`;
    // A request still running has nothing to count yet.
    return [how, outcomeSaid(r.outcome), fateSaid(r.fate), r.outcome === 'running' ? '' : cost]
      .filter(Boolean)
      .map((part) => `${part}.`)
      .join(' ');
  }
</script>

<div class="group" data-set={SETTING.usage} {@attach mark}>
  <h3 class="sr">{SETTING.usage}</h3>
  <!-- A phone's card pads what is directly in it, which a switch must not be. -->
  <div class="period">
    <Segmented label="Period" options={PERIODS} value={ai.period} onchange={(v) => ai.setPeriod(v as 'month' | 'all')} />
  </div>
  {#if usage}
    {#if usage.total.requests}
      <p class="sub said">{came(usage.total)}</p>
      {#each usage.rows as row (`${row.module}/${row.purpose}`)}
        <Row name="{row.name}: {row.label}" help={came(row.total, row.medianSeconds)} quiet />
      {/each}
    {:else}
      <p class="sub said">{ai.period === 'month' ? 'No AI requests this month.' : 'No AI requests yet.'}</p>
    {/if}
  {:else}
    <p class="quiet" role="status">{ai.usageFailed || 'Reading usage'}</p>
  {/if}
</div>
{#if ai.requests.length}
  <div class="group">
    <h3>Recent requests</h3>
    {#each ai.requests as r (r.id)}
      <Row name="{r.name}: {r.label}" help={said(r)} quiet />
    {/each}
    {#if ai.older !== null}
      <div class="add"><button type="button" class="btn" disabled={app.offline} onclick={() => ai.more()}>Show more</button></div>
    {/if}
  </div>
{/if}
