<!-- What AI has been used for and what it cost: the total, by day, broken down, then each request. -->
<script lang="ts">
  import type { Attachment } from 'svelte/attachments';
  import type { AiRequestRow, AiTotals } from '../lib/client/bindings';
  import Segmented from '../lib/design/Segmented.svelte';
  import { screenHost } from '../shell/screen-host';
  import { SETTING } from '../shell/setting-names';
  import { useApp } from '../shell/store.svelte';
  import { capital, counted } from '../shell/words';
  import {
    duration,
    fateSaid,
    money,
    outcomeSaid,
    tokens,
    when,
  } from './ai-usage';
  import Row from './Row.svelte';
  import UsageBreakdown from './UsageBreakdown.svelte';
  import UsageChart from './UsageChart.svelte';

  let { mark }: { mark: Attachment<HTMLElement> } = $props();

  const app = useApp();
  const ai = app.ai;
  const usage = $derived(ai.usage);
  /** Modules with something of their own to say about it. */
  const moduleParts = $derived(
    app.active.flatMap((m) => {
      const Part = app.isOn(m.id) ? app.ui(m.id)?.aiUsage : undefined;
      return Part ? [{ id: m.id, Part, host: screenHost(app, m.id) }] : [];
    }),
  );
  const PERIODS = [
    { value: 'month', label: 'This month' },
    { value: 'all', label: 'All time' },
  ];

  const quiet = (total: AiTotals) =>
    [
      total.usdWorkedOut ? `${money(total.usdWorkedOut)} worked out by Talaria` : '',
      total.noCost ? `${counted(total.noCost, 'request')} with no known cost` : '',
      total.failed ? `${total.failed} failed` : '',
    ]
      .filter(Boolean)
      .join(' · ');
  const unpriced = (models: string[]) =>
    `No known price for some requests to ${models.join(', ')}: only their tokens count.`;

  function said(r: AiRequestRow): string {
    const unknown = r.tokensIn === null && r.tokensOut === null && r.usd === null;
    const cost = [
      unknown ? 'Tokens and cost not reported' : tokens(r.tokensIn, r.tokensOut),
      unknown ? '' : r.usd === null ? 'cost not known' : `${money(r.usd)}${r.workedOut ? ' worked out' : ''}`,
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
      {@const total = usage.total}
      {@const rest = capital(quiet(total))}
      <div class="spent" role="group" aria-label="Total">
        <b class="big num">{total.usd === null ? 'Cost not known' : capital(money(total.usd))}</b>
        <span>{capital(tokens(total.tokensIn, total.tokensOut))}, in {counted(total.requests, 'request')}</span>
        {#if rest}<small>{rest}</small>{/if}
      </div>
      <p class="sub said">At the services’ prices per token, plan or not.</p>
      {#if usage.unpriced.length}<p class="sub said">{unpriced(usage.unpriced)}</p>{/if}
      {#if usage.days.length}<UsageChart days={usage.days} period={ai.period} />{/if}
    {:else}
      <p class="sub said">{ai.period === 'month' ? 'No AI requests this month.' : 'No AI requests yet.'}</p>
    {/if}
  {:else}
    <p class="quiet" role="status">{ai.usageFailed || 'Reading usage'}</p>
  {/if}
</div>
{#if usage?.total.requests}<UsageBreakdown {usage} />{/if}
{#if usage}
  {#each moduleParts as m (m.id)}
    <m.Part host={m.host} period={ai.period} read={usage} open={() => void app.go(m.id)} />
  {/each}
{/if}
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
