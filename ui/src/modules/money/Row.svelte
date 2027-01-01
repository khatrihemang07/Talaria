<!-- One payment in the list. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import Est from './Est.svelte';
  import Face from './Face.svelte';
  import { aboutRupees, rupees, signed } from './format';
  import { faceIcon, pillOf } from './looks';
  import Pill from './Pill.svelte';
  import type { MoneyCategory, MoneyRow } from './types';

  let {
    row,
    categories,
    slim,
    alone,
    selected,
    current,
    checked,
    box,
    off,
    open,
    focused,
    check,
    change,
  }: {
    row: MoneyRow;
    categories: MoneyCategory[];
    /** Little room: the account stands under the payee and the balance under the amount. */
    slim: boolean;
    /** The list is of this one account, which need not be named. */
    alone: boolean;
    /** The one open in the panel. */
    selected: boolean;
    /** The one Tab reaches. */
    current: boolean;
    checked: boolean;
    /** It can be ticked: always with a mouse, on touch only while selecting. */
    box: boolean;
    off: boolean;
    /** `keys`: by Enter or Space, which counts no clicks. */
    open: (row: MoneyRow, keys: boolean) => void;
    focused: (row: MoneyRow) => void;
    check: (row: MoneyRow, on: boolean) => void;
    change: (row: MoneyRow, anchor: HTMLElement) => void;
  } = $props();

  const incoming = $derived(row.way === 'in');
  const counted = $derived(row.way === 'out' || row.way === 'refund');
  // A phone, or an older saved copy, may give rows with neither of these.
  const instalment = $derived(
    row.instalment ? `Instalment ${row.instalment.number} of ${row.instalment.of}` : '',
  );
  const guessed = $derived(counted && !!row.guessed);
  const waiting = $derived(
    row.waiting != null ? `${aboutRupees(row.waiting)} waiting for a card statement` : '',
  );
  // These two come first, so that a cut line keeps them.
  const under = $derived(
    [instalment, waiting, slim && !alone ? row.account : '', row.way === 'refund' ? 'refund' : '', row.monthly ? 'every month' : '']
      .filter(Boolean)
      .join(' · '),
  );
  /** The chip would only say the face's icon again, so where there is little room it is words. */
  const same = $derived(
    faceIcon(categories, row.face, row.category, incoming) ===
      pillOf(categories, row.way, row.category).icon,
  );
  const amount = $derived(`${incoming || row.way === 'refund' ? '+' : ''}${rupees(row.amount)}`);
  /** What the account held after it: owed is a minus, with no word for it. */
  const held = $derived(row.balance ? signed(row.balance) : '');
</script>

<div class="item tx-row" class:full={!slim} class:on={selected} class:picked={checked} class:boxed={box} class:same data-key="money:{row.id}" data-list="all">
  {#if box}
    <label class="chk">
      <input type="checkbox" aria-label="Select {row.face.name}, {rupees(row.amount)}" tabindex={current ? 0 : -1} {checked} onchange={(e) => check(row, e.currentTarget.checked)} />
    </label>
  {/if}
  <button type="button" class="hit" tabindex={current ? 0 : -1} aria-current={selected || undefined} onclick={(e) => open(row, e.detail === 0)} onfocus={() => focused(row)}>
    <Face face={row.face} {categories} category={row.category} {incoming} />
    <span class="who">
      <b class="tx-cut">{row.face.name}</b>
      <!-- What waits for a statement is read in full, so that line wraps. -->
      <small class={waiting ? 'tx-wraps' : 'tx-cut'}>{#if same}<span class="catname">{`${pillOf(categories, row.way, row.category).name}${guessed ? ", AI's guess" : ''}${under ? ' · ' : ''}`}</span>{/if}{under}{#if row.note}<span class="noted"><Icon name="file" /><span class="sr">Has a note</span></span>{/if}</small>
    </span>
    <span class="sr">, {amount}</span>
  </button>
  <span class="cell">
    <Pill way={row.way} category={row.category} {categories} {guessed} change={counted ? (a) => change(row, a) : undefined} disabled={off} />
  </span>
  {#if slim}
    <span class="tx-money">
      <span class="tx-amt" class:in={incoming} class:muted={row.way === 'transfer' || row.way === 'loan'}>{amount}</span>
      {#if held}<small class="tx-held"><Est said={held} /></small>{/if}
    </span>
  {:else}
    <span class="tx-acct">
      {#if alone}
        {#if held}<span><Est said={held} /></span><small>balance after</small>{/if}
      {:else}
        <span class="tx-cut">{row.account}</span>
        {#if held}<small><Est said={held} /></small>{/if}
      {/if}
    </span>
    <span class="tx-amt" class:in={incoming} class:muted={row.way === 'transfer' || row.way === 'loan'}>{amount}</span>
  {/if}
</div>
