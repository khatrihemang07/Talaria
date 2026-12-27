<!-- One payment in full: in the pane beside the list, and in a dialog where there is no room. -->
<script lang="ts">
  import { tick } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import type { MoneyData } from './adapter';
  import Face from './Face.svelte';
  import { dayName, dayShort, plural, rupees } from './format';
  import { colourOf, find } from './looks';
  import Minis from './Minis.svelte';
  import Name from './Name.svelte';
  import Picker from './Picker.svelte';
  import Pill from './Pill.svelte';
  import type { MoneyRow, MoneyTransaction } from './types';

  let {
    t,
    host,
    go,
    all,
  }: {
    t: MoneyTransaction;
    host: ScreenHost;
    /** Show another payment in place of this one. */
    go: (row: MoneyRow) => void;
    /** Every payment of this payee, in the list. */
    all: (payee: string, name: string) => void;
  } = $props();

  const categories = $derived(host.data<MoneyData>().overview?.categories ?? []);
  const row = $derived(t.row);
  const payee = $derived(t.payee);
  const counted = $derived(row.way === 'out' || row.way === 'refund');
  const earlier = $derived(payee?.latest.filter((x) => x.id !== row.id) ?? []);
  const colour = $derived(
    row.way === 'in' ? 'var(--money-in)' : colourOf(find(categories, row.category)?.colour),
  );

  const noteKey = $derived(`money:note:${row.id}`);
  const note = $derived(host.draft(noteKey) ?? t.note);
  async function saveNote(id: string, key: string, was: string) {
    const text = host.draft(key)?.trim();
    if (text === undefined) return;
    if (text === was || (await host.act('note', { id, text }))) {
      if (host.draft(key)?.trim() === text) host.setDraft(key, undefined);
    }
  }

  const category = (anchor: HTMLElement) =>
    host.panel(
      {
        kind: 'menu',
        label: `Category for ${row.face.name}`,
        width: 376,
        component: Picker,
        props: {
          title: `Category for ${row.face.name}`,
          current: row.category,
          ids: [row.id],
          payee: payee && { id: payee.face.id, name: payee.face.name, payments: payee.payments },
        },
      },
      anchor,
    );
  const incoming = $derived(row.way === 'in');
  let box = $state<HTMLElement>();
  // The button goes with the transfer: the category it now has takes the keyboard.
  async function unlink() {
    const element = box;
    if (!(await host.act('not_transfer', { id: row.id }))) return;
    await tick();
    element?.querySelector<HTMLElement>('button[aria-label^="Category"], .tx-name button')?.focus();
  }
</script>

<div class="tx-detail" bind:this={box}>
  <header class="tx-dhead">
    <Face face={row.face} {categories} category={row.category} size="l" {incoming} />
    <Name face={payee?.face ?? row.face} was={payee?.was ?? null} {host} />
    <p class="tx-dfig" class:in={incoming}>{incoming || row.way === 'refund' ? '+' : ''}{rupees(row.amount, true)}</p>
    <Pill way={row.way} category={row.category} {categories} big change={counted ? category : undefined} disabled={host.off} />
    {#if row.way === 'refund'}<p class="sub">A refund: it lowers this category.</p>{/if}
    {#if t.onlyThis}<p class="sub">Chosen for this payment alone.</p>{/if}
    {#if payee?.monthly}<p class="sub">{payee.monthly}</p>{/if}
  </header>

  <dl class="tx-facts">
    <div><dt>Date</dt><dd>{dayName(row.date, true)}{t.time ? `, ${t.time}` : ''}</dd></div>
    <div><dt>{row.way === 'transfer' && t.transfer?.startsWith('To ') ? 'From' : 'Account'}</dt><dd>{t.account}</dd></div>
    {#if t.transfer}<div><dt>The other side</dt><dd>{t.transfer}</dd></div>{/if}
  </dl>

  <textarea
    class="field"
    rows="2"
    aria-label="Note"
    placeholder="Add a note"
    value={note}
    readonly={host.off}
    oninput={(e) => host.setDraft(noteKey, e.currentTarget.value)}
    onblur={() => saveNote(row.id, noteKey, t.note)}
  ></textarea>

  <details class="tx-printed">
    <summary><span>What the statement printed</span><Icon name="down" /></summary>
    {#each t.printed as p, i (i)}
      <code>{p.text}</code>
      <span class="sub">{p.from}</span>
    {/each}
  </details>

  {#if row.way === 'transfer' || row.way === 'loan'}
    <div class="tx-why">
      <p class="sub">{row.way === 'transfer' ? 'Money moving between your own accounts. It counts nowhere.' : 'Inside a loan account. It counts nowhere.'}</p>
      {#if t.canUnlink}
        <button type="button" class="btn" disabled={host.off} onclick={unlink}>This was not a transfer</button>
      {/if}
    </div>
  {/if}

  {#if payee}
    <section class="tx-sec" aria-label="Past months">
      <header class="tx-ch">
        <h3>Past months</h3>
        <span class="sub">{rupees(incoming ? payee.received : payee.paid)} {incoming ? 'received' : 'paid'} in all</span>
      </header>
      <Minis name="{payee.face.name} by month" columns={payee.columns} on={row.date.slice(0, 7)} {colour} labels />
    </section>
    {#if earlier.length}
      <section class="tx-sec" aria-label="Other payments">
        <header class="tx-ch"><h3>Other payments</h3></header>
        {#each earlier.slice(0, 5) as x (x.id)}
          <button type="button" class="tx-line" onclick={() => go(x)}>
            <span class="d">{dayShort(x.date)}</span>
            <span class="grow tx-cut sub">{x.account}</span>
            <span class="tx-amt" class:in={x.way === 'in'}>{x.way === 'in' || x.way === 'refund' ? '+' : ''}{rupees(x.amount)}</span>
          </button>
        {/each}
        {#if payee.payments > 6}
          <button type="button" class="link tx-all" onclick={() => all(payee.face.id!, payee.face.name)}>Show all {plural(payee.payments, 'payment')}</button>
        {/if}
      </section>
    {:else}
      <p class="sub">This is the only payment with them.</p>
    {/if}
  {/if}
</div>
