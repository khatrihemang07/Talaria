<!-- What comes back on an account each month, with a tick where it has come. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import { aboutRupees, monthName, rupees } from './format';
  import type { MoneyRepeat } from './types';

  let {
    repeats,
    today,
    payee,
  }: { repeats: MoneyRepeat[]; today: string; payee: (id: string, name: string) => void } = $props();
  const when = (r: MoneyRepeat) =>
    r.incoming ? `In, ${r.day.charAt(0).toLowerCase()}${r.day.slice(1)}` : r.day;
  const amount = (r: MoneyRepeat) => {
    const said = r.seen ? rupees(r.amount) : `about ${aboutRupees(r.amount)}`;
    return r.incoming ? `+${said}` : said;
  };
</script>

{#snippet row(r: MoneyRepeat)}
  <span class="g">{r.face.name}<small>{when(r)}</small></span>
  <b>{amount(r)}</b>
  <span class="tx-came" class:no={!r.seen} aria-hidden="true">{#if r.seen}<Icon name="check" />{/if}</span>
  <span class="sr">, {r.seen ? 'has come' : 'not yet'}</span>
{/snippet}

<section class="surface tx-box" aria-label="What repeats">
  <header>
    <h3>What repeats</h3>
    <span>{monthName(today)} so far</span>
  </header>
  {#each repeats as r, i (i)}
    {#if r.face.id}
      <button type="button" class="tx-acline" data-at="repeat-{r.face.id}" onclick={() => payee(r.face.id!, r.face.name)}>{@render row(r)}</button>
    {:else}
      <p class="tx-acline">{@render row(r)}</p>
    {/if}
  {/each}
</section>
