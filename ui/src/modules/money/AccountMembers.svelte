<!--
  The accounts of a group, unfolded beneath its row: cards under the bill they share, and those
  long silent behind one more press.
-->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import { ending, figure, KIND_ICON } from './accounts-words';
  import Est from './Est.svelte';
  import { monthFull, monthName, plural } from './format';
  import type { MoneyHolding, MoneyMember } from './types';

  let {
    holding: h,
    today,
    open,
    older,
    showOlder,
  }: {
    holding: MoneyHolding;
    today: string;
    open: (id: string) => void;
    older: boolean;
    showOlder: () => void;
  } = $props();

  type Block = { title: string; amount: string; members: MoneyMember[] };
  const blocks = $derived.by((): Block[] => {
    if (h.kind !== 'card') return [{ title: '', amount: '', members: h.accounts }];
    const bills = h.lines.map((line) => ({
      title: line.accounts.length > 1 ? 'One bill' : 'Own bill',
      amount: figure(line.balance),
      members: h.accounts.filter((m) => line.accounts.some((a) => a.id === m.id)),
    }));
    const billed = new Set(bills.flatMap((b) => b.members.map((m) => m.id)));
    const rest = h.accounts.filter((m) => !billed.has(m.id));
    return [...bills, { title: '', amount: '', members: rest }].filter((b) => b.members.length);
  });
  /** What a bank account or loan held. Cards say theirs over their bill. */
  const amountOf = (id: string) => {
    const line = h.kind === 'card' ? undefined : h.lines.find((l) => l.accounts[0]?.id === id);
    return line ? figure(line.balance) : '';
  };
  /** The last day any of the older ones was used, said as its month. */
  const lastUsed = $derived.by(() => {
    const to = h.older.flatMap((m) => (m.to ? [m.to] : [])).sort().at(-1);
    if (!to) return '';
    return to.slice(0, 4) === today.slice(0, 4) ? monthName(to) : monthFull(to.slice(0, 7));
  });
  const noun = $derived(h.kind === 'card' ? 'card' : h.kind === 'bank' ? 'account' : 'loan');
</script>

{#snippet member(m: MoneyMember)}
  <button type="button" class="tx-brow kid" data-at="acc-{m.id}" onclick={() => open(m.id)}>
    <span class="tx-btile" class:stone={h.kind !== 'bank'} aria-hidden="true"><Icon name={KIND_ICON[h.kind]} /></span>
    <span class="who">
      <b>{m.name}</b>
      {#if ending(m)}<small>{ending(m)}</small>{/if}
      {#if m.gap}<small class="tx-missing"><Icon name="warn" />Statements missing</small>{/if}
    </span>
    <span class="amt"><b><Est said={amountOf(m.id)} /></b></span>
    <span class="chev" aria-hidden="true"><Icon name="chevron" /></span>
  </button>
{/snippet}

<div class="tx-members" role="group" aria-label={h.name}>
  {#each blocks as block, i (i)}
    {#if block.title}
      <p class="tx-bill"><span>{block.title}</span><span><Est said={block.amount} /></span></p>
    {/if}
    {#each block.members as m (m.id)}{@render member(m)}{/each}
  {/each}
  {#if h.older.length}
    <button type="button" class="tx-olderbtn" aria-expanded={older} onclick={showOlder}>
      {plural(h.older.length, `older ${noun}`)}{lastUsed ? `, not used since ${lastUsed}` : ''}
    </button>
    {#if older}
      {#each h.older as m (m.id)}{@render member(m)}{/each}
    {/if}
  {/if}
</div>
