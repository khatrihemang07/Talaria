<!-- The one thing a row offers: what a waiting job needs, Start again, or its place in line. -->
<script module lang="ts">
  export type Order = {
    first: boolean;
    last: boolean;
    up: (from: HTMLElement) => void;
    down: (from: HTMLElement) => void;
    grab: (e: PointerEvent & { currentTarget: HTMLElement }) => void;
  };
</script>

<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import { acts } from './adapter';
  import RowOptions from './RowOptions.svelte';
  import type { ApplyRow } from './types';
  import { STOPS, titleOf } from './words';

  let { host, row, order, needs }: { host: ScreenHost; row: ApplyRow; order: Order | null; needs: () => string[] } =
    $props();

  const label = $derived(`${titleOf(row)}${row.company ? ` at ${row.company}` : ''}`);
  /** A job that waits for a mail: what it asks is opened, what may be about it is checked. */
  const heard = $derived(row.heard === 'asks' || row.heard === 'offer' ? 'Open' : row.probable ? 'Check' : 'Open');
  const word = $derived(row.stage === 'needs_you' ? (row.stop ? STOPS[row.stop].act : heard) : undefined);
  const waits = $derived(row.state === 'ready' || row.state === 'queued');
  const options = (from: HTMLElement) =>
    host.panel({ label: `Options for ${label}`, kind: 'menu', component: RowOptions, props: { id: row.id } }, from);
  const again = () => {
    const { name, input } = acts.start([row.id]);
    void host.act(name, input);
  };
</script>

{#if word}
  <button type="button" class="rowact" aria-label="{word}: {label}" onclick={() => host.open(row.id, { keys: needs, main: word !== 'Check' })}>{word}</button>
{:else}
  <span class="arrows">
    {#if row.again}
      <button type="button" class="rowact" aria-label="Start again: {label}" disabled={host.off} onclick={again}>Start again</button>
    {:else if order}
      <span class="grip" aria-hidden="true" title="Drag to reorder" onpointerdown={order.grab}><Icon name="grip" /></span>
      <button type="button" class="ibtn" aria-label="Move up: {label}" title="Move up" data-move={row.id} data-way="up" disabled={order.first || host.off} onclick={(e) => order.up(e.currentTarget)}><Icon name="up" /></button>
      <button type="button" class="ibtn" aria-label="Move down: {label}" title="Move down" data-move={row.id} data-way="down" disabled={order.last || host.off} onclick={(e) => order.down(e.currentTarget)}><Icon name="down" /></button>
    {/if}
    {#if waits}
      <button type="button" class="ibtn" aria-label="Options: {label}" title="Options" aria-haspopup="dialog" onclick={(e) => options(e.currentTarget)}><Icon name="more" /></button>
    {/if}
  </span>
{/if}
