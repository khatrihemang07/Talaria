<!-- The top of Banking: what is to pay, and what was spent this week. -->
<script lang="ts">
  import type { MailSectionItems } from './types';
  import { total, week } from './format';
  import Items from './Items.svelte';
  import type { Screen } from './view.svelte';

  let { screen, due, paid }: { screen: Screen; due: MailSectionItems; paid: MailSectionItems | undefined } = $props();
  const sum = $derived(total(due.items.filter((i) => i.need).map((i) => i.amount)));
  const owing = $derived(due.items.some((i) => i.need));
  const spent = $derived(week(paid?.items ?? [], screen.host.now.date));
  const most = $derived(Math.max(1, ...spent.days.map((d) => d.value)));
</script>

<div class="f-bank">
  <section class="f-soft f-topay" aria-label="To pay" data-section={due.id}>
    <span class="f-cap">{owing ? 'To pay' : 'Nothing to pay'}</span>
    {#if sum}<b class="f-bigsum">{sum}</b>{/if}
    <Items {screen} items={due.items} form="due" />
  </section>
  {#if spent.any}
    <section class="f-week" aria-label="Spent this week">
      <span class="f-cap">Spent this week</span>
      <b class="f-weeksum">{spent.sum}</b>
      <div class="f-bars" role="img" aria-label="By day: {spent.days.map((d) => `${d.name} ${d.text}`).join(', ')}">
        {#each spent.days as day, i (i)}
          <span title={day.text} aria-hidden="true">
            <small>{day.value ? day.text : ''}</small>
            <i class:today={i === 6} style="height:{day.value ? Math.max(4, Math.round((day.value / most) * 56)) : 2}px"></i>
            <em>{day.name}</em>
          </span>
        {/each}
      </div>
    </section>
  {/if}
</div>
