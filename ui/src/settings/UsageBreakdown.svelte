<!-- The total by what it was for, by model or by connection, dearest first. -->
<script lang="ts">
  import type { AiUsageView } from '../lib/client/bindings';
  import Icon from '../lib/design/Icon.svelte';
  import Segmented from '../lib/design/Segmented.svelte';
  import { capital } from '../shell/words';
  import { count, duration, type Group, money, ranked, tokens } from './ai-usage';

  let { usage }: { usage: AiUsageView } = $props();

  const BY = [
    { value: 'use', label: 'Use' },
    { value: 'model', label: 'Model' },
    { value: 'connection', label: 'Connection' },
  ];
  let by = $state('use');
  /** Two may go by the same name, so each key counts those before it. */
  const keyed = (list: AiUsageView['models']) =>
    list.map((g, i) => ({
      key: `${by}:${g.name}:${list.slice(0, i).filter((o) => o.name === g.name).length}`,
      name: g.name ?? 'Model not named',
      total: g.total,
    }));
  const groups = $derived<Group[]>(
    ranked(
      by === 'use'
        ? usage.rows.map((r) => ({
            key: `use:${r.module}/${r.purpose}`,
            name: `${r.name}: ${r.label}`,
            total: r.total,
            seconds: r.medianSeconds,
          }))
        : keyed(by === 'model' ? usage.models : usage.connections),
    ),
  );
  /** Of all the known cost, where there is any. */
  const share = (usd: number | null) =>
    usd === null || !usage.total.usd ? null : (usd / usage.total.usd) * 100;
  const percent = (part: number) => (part > 0 && part < 1 ? 'under 1%' : `${Math.round(part)}%`);
  const reported = (n: number | null) => (n === null ? 'Not reported' : count(n));

  function rest(g: Group): [string, string][] {
    const { total } = g;
    const priced = total.requests - total.noCost;
    return [
      ['Requests', count(total.requests)],
      ['New tokens', reported(total.fresh)],
      ['From cache', reported(total.cacheRead)],
      ['Written to cache', reported(total.cacheWritten)],
      ['Written out', reported(total.tokensOut)],
      ['Of which thinking', reported(total.thinking)],
      [
        'Average cost per request',
        total.usd === null || priced < 1 ? 'Not known' : capital(money(total.usd / priced)),
      ],
      ...(g.seconds === undefined
        ? []
        : [['Typically takes', g.seconds === null ? 'Not known' : duration(g.seconds)] as [string, string]]),
      ['Failures', total.failed ? String(total.failed) : 'None'],
    ];
  }
</script>

<div class="group">
  <h3>Breakdown</h3>
  <div class="use-by">
    <Segmented label="Break down by" options={BY} value={by} onchange={(v) => (by = v)} />
  </div>
  <!-- A phone's card pads what is directly in it, so the rows are in one block. -->
  <div>
    {#each groups as g (g.key)}
      {@const part = share(g.total.usd)}
      <details class="use-row">
        <summary>
          <span class="top">
            <span class="fold" aria-hidden="true"><Icon name="chevron" /></span>
            <b>{g.name}</b>
            <span class="num">{g.total.usd === null ? 'Cost not known' : capital(money(g.total.usd))}</span>
          </span>
          <span class="share" aria-hidden="true"><i style:width="{part ?? 0}%"></i></span>
          <small>{capital(tokens(g.total.tokensIn, g.total.tokensOut))}{#if part !== null}{' · '}{percent(part)}<span class="sr">{' of the cost'}</span>{/if}</small>
        </summary>
        <dl>
          {#each rest(g) as [name, value] (name)}
            <div><dt>{name}</dt><dd>{value}</dd></div>
          {/each}
        </dl>
      </details>
    {/each}
  </div>
</div>
