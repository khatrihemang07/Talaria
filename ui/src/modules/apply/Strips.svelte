<!-- The five stages and one week. Pressing one filters the table by it, pressing again lets go. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import { shortDate } from '../../shell/dates';
  import type { ApplyList, ApplyStage } from './types';
  import { addDays, type ApplyView } from './view';
  import { STAGES } from './words';

  let { host, list, view }: { host: ScreenHost; list: ApplyList; view: ApplyView } = $props();

  const count = (stage: ApplyStage) => list.stages[stage === 'needs_you' ? 'needsYou' : stage];
  const monday = $derived(list.week.days[0]?.date ?? host.now.date);
  const weekday = (date: string) => shortDate(date).split(' ')[0]!;
  const day = (date: string) => Number(date.slice(8));

  let days = $state<HTMLElement>();
  /** Where the days scroll, the day chosen, or else today, is in sight. */
  $effect(() => {
    void list.week.days;
    const cell = days?.querySelector<HTMLElement>('[aria-pressed="true"], .today');
    if (days && cell) days.scrollLeft = cell.offsetLeft + cell.offsetWidth - days.offsetLeft - days.clientWidth;
  });

  function stage(id: ApplyStage) {
    const folded = { ...view.folded };
    delete folded[id];
    host.setView({ stage: view.stage === id ? null : id, folded });
  }
</script>

<div class="overview">
  <div class="stages" role="group" aria-label="Stages">
    {#each STAGES as s (s.id)}
      <button type="button" class="stage" aria-pressed={view.stage === s.id} onclick={() => stage(s.id)}>
        <span>{s.short}</span><b>{count(s.id)}</b>
      </button>
    {/each}
  </div>
  <div class="week" role="group" aria-label="Week of {shortDate(monday)}">
    <button type="button" class="ibtn" aria-label="Earlier week" disabled={!list.week.earlier} onclick={() => host.setView({ week: addDays(monday, -7), day: null })}><Icon name="back" /></button>
    <div class="days" bind:this={days}>
      {#each list.week.days as d (d.date)}
        {@const future = d.date > host.now.date}
        <button
          type="button"
          class="dcell"
          class:today={d.date === host.now.date}
          disabled={future}
          aria-pressed={future ? undefined : view.day === d.date}
          aria-current={d.date === host.now.date ? 'date' : undefined}
          aria-label="{shortDate(d.date)}, {future ? 'still to come' : `${d.count} ${view.stage === 'applied' ? 'applied' : 'updated'}`}"
          onclick={() => host.setView({ day: view.day === d.date ? null : d.date })}
        >
          <span>{host.phone ? weekday(d.date).slice(0, 2) : weekday(d.date)} {day(d.date)}</span><b>{future ? '' : d.count}</b>
        </button>
      {/each}
    </div>
    <button type="button" class="ibtn" aria-label="Later week" disabled={!list.week.later} onclick={() => host.setView({ week: addDays(monday, 7), day: null })}><Icon name="chevron" /></button>
  </div>
</div>
