<!-- People and shops nobody has placed, a card each, largest first. -->
<script lang="ts">
  import { tick } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import type { PanelHost } from '../../lib/modules/types';
  import type { MoneyData } from './adapter';
  import Face from './Face.svelte';
  import { dayShort, monthName, plural, rupees } from './format';
  import { lookOf } from './looks';
  import Tile from './Tile.svelte';
  import type { MoneyWho } from './types';
  import { reading } from './reading.svelte';

  let { host }: { host: PanelHost } = $props();
  const data = $derived(host.data<MoneyData>());
  const categories = $derived(data.overview?.categories ?? []);
  const who = reading<MoneyWho>(
    () => 'who',
    () => host.data(),
    () => host.query('who', null),
  );
  let skipped = $state<string[]>([]);
  const names = $derived((who.value?.names ?? []).filter((n) => !skipped.includes(n.face.id!)));
  const next = $derived(names[0]);

  /** The usual answers; the rest are behind Something else. */
  const FIRST = ['people.friends', 'family', 'home.rent', 'food.eating_out', 'food.groceries', 'transport'];
  const RARELY = ['shopping', 'loans', 'investments', 'other'];
  const choosable = $derived(categories.filter((c) => c.id !== 'unsorted' && c.counts));
  const first = $derived.by(() => {
    const usual = FIRST.flatMap((id) => choosable.filter((c) => c.id === id));
    const own = choosable.filter((c) => !c.parent && !FIRST.includes(c.id) && !RARELY.includes(c.id));
    return usual.length ? [...usual, ...own] : choosable.slice(0, 6);
  });
  let more = $state(false);
  const chips = $derived(more ? categories.filter((c) => c.id !== 'unsorted') : first);

  let box = $state<HTMLElement>();
  /** A double press must not place the name that has just arrived. */
  let last = 0;
  async function move(run: () => unknown) {
    if (Date.now() - last < 400) return;
    last = Date.now();
    await run();
    more = false;
    await tick();
    box?.querySelector<HTMLElement>('[data-first]')?.focus({ preventScroll: true });
  }
  const place = (category: string) =>
    move(() => host.act('place', { id: next!.face.id!, category }));
</script>

<header class="mh">
  <b>Who is this?</b>
  <span class="pos" aria-live="polite">{next ? `${plural(names.length, 'name')} left` : ''}</span>
  <button type="button" class="ibtn" aria-label="Close" onclick={() => host.close()}><Icon name="close" /></button>
</header>
<div class="tx-who" bind:this={box}>
  {#if !who.value}
    <p class="quiet" role="status">{who.failed ? 'That is not in the saved copy.' : 'Reading'}</p>
  {:else if !next}
    <div class="done">
      <span class="tx-big" aria-hidden="true"><Icon name="check" /></span>
      <h2>{skipped.length ? 'That is all for now' : 'Everyone is placed'}</h2>
      <p class="sub">New names show up here as statements come in.</p>
      <button type="button" class="btn primary" data-first onclick={() => host.close()}>Done</button>
    </div>
  {:else}
    <div class="who-head">
      <Face face={next.face} {categories} size="xl" />
      <h2>{next.face.name}</h2>
      <p class="sub">{rupees(next.total)} in {plural(next.payments, 'payment')} since {monthName(next.since)}</p>
    </div>
    {#if host.offReason}<p class="sub off" role="status">{host.offReason}</p>{/if}
    <div class="pays">
      {#each next.latest as pay, i (i)}
        <div class="pay">
          <span>{dayShort(pay.date)}</span>
          <span class="sub">{pay.account}{pay.message ? ` · “${pay.message}”` : ''}</span>
          <b>{rupees(pay.amount)}</b>
        </div>
      {/each}
    </div>
    <div class="chips" role="group" aria-label="Place {next.face.name} in">
      {#each chips as c, i (c.id)}
        <button type="button" class="tx-cchip" style:--c={lookOf(categories, c.id).colour} data-first={i === 0 || undefined} disabled={host.off} onclick={() => place(c.id)}>
          <Tile {categories} id={c.id} small /><span>{c.name}</span>
        </button>
      {/each}
      {#if !more}
        <button type="button" class="tx-cchip else" disabled={host.off} onclick={() => (more = true)}><Icon name="dots" /><span>Something else</span></button>
      {/if}
    </div>
    <footer>
      <button type="button" class="btn" onclick={() => move(() => (skipped = [...skipped, next!.face.id!]))}>Skip</button>
      <span class="sub">Placing them covers all their payments</span>
    </footer>
  {/if}
</div>
