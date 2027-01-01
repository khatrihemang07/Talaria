<!--
  Choosing a category, for one payment, several, or everything paid to someone. With one payment of
  a payee paid before, it asks which of the two is meant.
-->
<script lang="ts">
  import { tick } from 'svelte';
  import type { PanelHost } from '../../lib/modules/types';
  import type { MoneyData } from './adapter';
  import { plural } from './format';
  import { lookOf } from './looks';
  import Tree from './Tree.svelte';

  let {
    title,
    current = null,
    ids = [],
    payee = null,
    after = undefined,
    host,
  }: {
    title: string;
    current?: string | null;
    /** The payments. Empty with a payee, for everything paid to them. */
    ids?: string[];
    payee?: { id: string; name: string; payments: number } | null;
    /** Run once the payments are moved. */
    after?: () => void;
    host: PanelHost;
  } = $props();

  const categories = $derived(host.data<MoneyData>().overview?.categories ?? []);
  let chosen = $state<string | null>(null);
  let box = $state<HTMLElement>();

  async function choose(category: string) {
    if (category === current) return host.close();
    if (ids.length === 1 && payee && payee.payments > 1) {
      chosen = category;
      await tick();
      return box?.querySelector<HTMLElement>('.btn')?.focus();
    }
    if (ids.length) move(category, false);
    else if (payee) {
      host.close();
      void host.act('place', { id: payee.id, category });
    }
  }

  function move(category: string, all: boolean) {
    host.close();
    after?.();
    void host.act('categorise', { ids, category, payee: all });
  }
</script>

<div class="tx-picker" bind:this={box}>
  {#if chosen && payee}
    <h2>Move to {lookOf(categories, chosen).name}</h2>
    <button type="button" class="btn primary" disabled={host.off} onclick={() => move(chosen!, true)}>All payments to {payee.name}</button>
    <p class="sub">{plural(payee.payments, 'payment')}, and those still to come</p>
    <button type="button" class="btn" disabled={host.off} onclick={() => move(chosen!, false)}>Only this one</button>
  {:else}
    <Tree {title} {current} {choose} {host} />
  {/if}
</div>
