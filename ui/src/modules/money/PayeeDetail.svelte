<!-- What is paid to someone, month by month: beside Every month, or in a dialog. -->
<script lang="ts">
  import { shrinkToFit } from '../../lib/design/fit';
  import type { ScreenHost } from '../../lib/modules/types';
  import type { MoneyData } from './adapter';
  import Face from './Face.svelte';
  import Guess from './Guess.svelte';
  import { dayShort, plural, rupees } from './format';
  import { colourOf, find } from './looks';
  import Minis from './Minis.svelte';
  import Name from './Name.svelte';
  import Picker from './Picker.svelte';
  import Pill from './Pill.svelte';
  import type { MoneyPayee, MoneyRow } from './types';

  let {
    payee,
    host,
    go,
    all,
  }: {
    payee: MoneyPayee;
    host: ScreenHost;
    go: (row: MoneyRow) => void;
    all: (payee: string, name: string) => void;
  } = $props();

  const categories = $derived(host.data<MoneyData>().overview?.categories ?? []);
  const colour = $derived(colourOf(find(categories, payee.category)?.colour));
  const month = $derived(host.data<MoneyData>().monthly?.month ?? null);
  /** Someone who only pays the user: the months and the figures are of what came in. */
  const incoming = $derived(payee.payments === 0 && payee.received > 0);
  const inAll = $derived(incoming ? payee.received : payee.paid);
  /** What it costs a time where it repeats, else all of it. */
  const amount = $derived(payee.monthly ? (payee.latest[0]?.amount ?? inAll) : inAll);

  const category = (anchor: HTMLElement) =>
    host.panel(
      {
        kind: 'menu',
        label: `All payments to ${payee.face.name}`,
        width: 484,
        component: Picker,
        props: {
          title: `All payments to ${payee.face.name}`,
          current: payee.category,
          guessed: payee.guessed,
          payee: { id: payee.face.id, name: payee.face.name, payments: payee.payments },
        },
      },
      anchor,
    );
</script>

<div class="tx-detail">
  <header class="tx-dhead">
    <Face face={payee.face} {categories} category={payee.category} size="l" />
    <Name face={payee.face} was={payee.was} {host} />
    <p class="tx-dfig"><span {@attach shrinkToFit}>{rupees(amount, true)}</span></p>
    <p class="sub">{payee.monthly ?? (incoming ? 'Money in, in all' : `${plural(payee.payments, 'payment')} in all`)}</p>
    <Pill way="out" category={payee.category} {categories} big guessed={payee.guessed} change={category} disabled={host.off} />
    {#if payee.guessed && payee.face.id && payee.category}<Guess id={payee.face.id} who={payee.face.name} category={payee.category} {host} change={category} />{/if}
  </header>
  <section class="tx-sec" aria-label="Month by month">
    <header class="tx-ch">
      <h3>Month by month</h3>
      <span class="sub">{rupees(inAll)} {incoming ? 'received ' : ''}in all</span>
    </header>
    <Minis name="{payee.face.name} by month" columns={payee.columns} on={month} {colour} labels />
  </section>
  <section class="tx-sec" aria-label="Payments">
    <header class="tx-ch"><h3>Payments</h3></header>
    {#each payee.latest.slice(0, 10) as x (x.id)}
      <button type="button" class="tx-line" onclick={() => go(x)}>
        <span class="d">{dayShort(x.date)}</span>
        <span class="grow tx-cut sub">{x.account}</span>
        <span class="tx-amt" class:in={x.way === 'in'}>{x.way === 'in' || x.way === 'refund' ? '+' : ''}{rupees(x.amount)}</span>
      </button>
    {/each}
    {#if payee.entries > 10}
      <button type="button" class="link tx-all" onclick={() => all(payee.face.id!, payee.face.name)}>Show all {plural(payee.entries, 'transaction')}</button>
    {/if}
  </section>
</div>
