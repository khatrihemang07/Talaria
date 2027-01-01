<!-- One payment in full: in the panel beside the list, and in a dialog where there is no room. -->
<script lang="ts">
  import { shrinkToFit } from '../../lib/design/fit';
  import { tick } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import type { MoneyData } from './adapter';
  import AfterCards from './AfterCards.svelte';
  import Est from './Est.svelte';
  import Face from './Face.svelte';
  import Guess from './Guess.svelte';
  import { LEFT_FROM, openAccount, openDay, type Other, SELECTED } from './go';
  import { approx, dayBrief, dayName, dayShort, names, plural, rupees, signed } from './format';
  import { colourOf, find } from './looks';
  import Minis from './Minis.svelte';
  import Name from './Name.svelte';
  import Picker from './Picker.svelte';
  import Pill from './Pill.svelte';
  import type { MoneyTransaction } from './types';
  import Unsaved from './Unsaved.svelte';

  let {
    t,
    host,
    go,
    all,
    away = (run) => run(),
    close,
  }: {
    t: MoneyTransaction;
    host: ScreenHost;
    /** Show another payment in place of this one. */
    go: (to: Other, keys?: boolean) => void;
    /** Every payment of this payee, in the list. */
    all: (payee: string, name: string) => void;
    /** Leaves where this is shown for another place: a dialog closes first. */
    away?: (run: () => void) => void;
    /** The panel's cross. A dialog has its own. */
    close?: () => void;
  } = $props();

  const categories = $derived(host.data<MoneyData>().overview?.categories ?? []);
  const row = $derived(t.row);
  const payee = $derived(t.payee);
  const counted = $derived(row.way === 'out' || row.way === 'refund');
  const guessed = $derived(counted && !!row.guessed);
  const plan = $derived(t.plan ?? null);
  /** The purchase, where it is known, and then each instalment of it. */
  const bought = $derived(
    plan
      ? [
          ...(plan.purchase ? [{ x: plan.purchase, part: 'Purchase' }] : []),
          ...plan.instalments.map((x) => ({
            x,
            part: x.instalment ? `${x.instalment.number} of ${x.instalment.of}` : '',
          })),
        ]
      : [],
  );
  const cards = $derived(t.cardsPaid ?? []);
  const waiting = $derived(row.waiting ?? null);
  /** A payment of card bills, from the side that paid. */
  const paysCards = $derived(cards.length > 0 || waiting !== null);
  // The card's own side of such a payment: a transfer on a card that is no part of a plan.
  const accounts = $derived(host.data<MoneyData>().overview?.accounts ?? []);
  const onCard = $derived(accounts.find((a) => a.id === row.accountId)?.kind === 'card');
  /** A card's side of a payment is listed in the card's own list alone. */
  const paidOn = (card: string) => accounts.find((a) => a.name === card)?.id;
  const paidFor = $derived(paysCards || (row.way === 'transfer' && onCard && !plan));
  /** A press of Enter or Space counts no clicks. */
  const press = (to: Other) => (e: MouseEvent) => go(to, e.detail === 0);
  const earlier = $derived(payee?.latest.filter((x) => x.id !== row.id) ?? []);
  /** To another place from the panel, which is not to be found open on coming back. */
  const leaveFor = (run: () => void) => {
    // Read now: in a dialog the payment is gone once it has closed.
    const left = JSON.stringify({ id: row.id, date: row.date });
    away(() => {
      host.setDraft(LEFT_FROM, left);
      host.setDraft(SELECTED, undefined);
      run();
    });
  };
  // Each is given what it needs: the panel and its payment go with `leaveFor`.
  const toAccount = (id: string) => leaveFor(() => openAccount(host, id));
  const toDay = (day: string) => leaveFor(() => openDay(host, day));
  /** Why a payment no statement tells of is here. */
  const TOLD = {
    statement: '',
    app_so_far: 'From PhonePe. No statement covers this day yet.',
    app_alone: 'From PhonePe. The statement for this day does not list it.',
  };
  const colour = $derived(
    row.way === 'in' ? 'var(--money-in)' : colourOf(find(categories, row.category)?.colour),
  );

  const noteKey = $derived(`money:note:${row.id}`);
  /** What the note said when the typing began. */
  const wasKey = $derived(`money:note-was:${row.id}`);
  const typed = $derived(host.draft(noteKey));
  const note = $derived(typed ?? t.note);
  let typing = $state(false);
  let saving = $state(false);
  const unsaved = $derived(
    typed !== undefined && !typing && !saving && typed.trim() !== t.note,
  );
  const changed = $derived(host.draft(wasKey) !== undefined && host.draft(wasKey) !== t.note);

  function type(text: string) {
    if (host.draft(wasKey) === undefined) host.setDraft(wasKey, t.note);
    host.setDraft(noteKey, text);
  }
  function forget(key: string, was: string) {
    host.setDraft(key, undefined);
    host.setDraft(was, undefined);
  }
  async function saveNote(id: string, key: string, was: string, saved: string) {
    const text = host.draft(key)?.trim();
    if (text === undefined) return;
    saving = true;
    if (text === saved || (await host.act('note', { id, text }))) {
      if (host.draft(key)?.trim() === text) forget(key, was);
    }
    saving = false;
  }
  /** Leaving the box saves, unless that would replace what the user has not seen. */
  function leave() {
    typing = false;
    if (changed && typed?.trim() !== t.note) return;
    void saveNote(row.id, noteKey, wasKey, t.note);
  }

  const category = (anchor: HTMLElement) =>
    host.panel(
      {
        kind: 'menu',
        label: `Category for ${row.face.name}`,
        width: 484,
        component: Picker,
        props: {
          title: `Category for ${row.face.name}`,
          current: row.category,
          ids: [row.id],
          guessed,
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

{#snippet line(date: string, part: string, amount: number)}
  <span class="d">{dayBrief(date, host.now.date)}</span>{' '}
  <span class="grow tx-cut sub">{part}</span>{' '}
  <span class="tx-amt">{rupees(amount)}</span>
{/snippet}

<div class="tx-detail" bind:this={box}>
  <header class="tx-dtop">
    <Face face={row.face} {categories} category={row.category} {incoming} />
    <div class="tx-dwho">
      <Name face={payee?.face ?? row.face} was={payee?.was ?? null} {host} />
      <Pill way={row.way} category={row.category} {categories} {guessed} change={counted ? category : undefined} disabled={host.off} />
    </div>
    <p class="tx-dfig" class:in={incoming}><span {@attach shrinkToFit}>{incoming || row.way === 'refund' ? '+' : ''}{rupees(row.amount)}</span></p>
    {#if close}<button type="button" class="ibtn" aria-label="Close" onclick={close}><Icon name="close" /></button>{/if}
  </header>
  {#if guessed && payee?.face.id && row.category}<Guess id={payee.face.id} who={payee.face.name} category={row.category} {host} change={category} />{/if}
  {#if row.way === 'refund'}<p class="sub">A refund: it lowers this category.</p>{/if}
  {#if TOLD[t.told]}<p class="sub">{TOLD[t.told]}</p>{/if}
  {#if t.onlyThis}<p class="sub">Chosen for this payment alone.</p>{/if}
  {#if payee?.monthly}<p class="sub">{payee.monthly}</p>{/if}

  <dl class="tx-facts">
    <div><dt>Date</dt><dd>{dayName(row.date, true)}{t.time ? `, ${t.time.slice(0, 5)}` : ''}</dd></div>
    <div><dt>{row.way === 'transfer' && t.transfer?.startsWith('To ') ? 'From' : 'Account'}</dt><dd><button type="button" class="link" onclick={() => toAccount(row.accountId)}>{t.account}</button></dd></div>
    {#if t.transfer && !paysCards}
      <div>
        <dt>The other side</dt><dd>{t.transfer}</dd>
        <!-- It has no row of its own in the list, so what it held after is said here. -->
        {#if t.transferAfter}<dd class="tx-funder"><Est said="{signed(t.transferAfter)} after" /></dd>{/if}
      </div>
    {/if}
    {#if t.after}
      <!-- A loan says what is still owed of it; a card's is a balance below nothing. -->
      <div>
        <dt>{t.after.owed && !onCard ? 'Owed after' : 'Balance after'}</dt><dd><Est said={signed(t.after)} /></dd>
        {#if t.afterWith.length}<dd class="tx-funder">with {names(t.afterWith)}</dd>{/if}
      </div>
    {/if}
    <!-- Of the day's end: banks print no time, so payments of two banks have no order. -->
    {#if t.net && t.net.amount !== null}
      <div>
        <dt>Net balance that day</dt>
        <dd><button type="button" class="link" onclick={() => toDay(row.date)}><Est said={approx(rupees(t.net.amount), t.net.estimated)} /></button></dd>
        {#if t.net.incomplete}<dd class="tx-funder">not every bank is in it</dd>{/if}
        {#if t.net.afterCards}<dd class="tx-funder"><AfterCards after={t.net.afterCards} bare /></dd>{/if}
      </div>
    {/if}
  </dl>

  <textarea
    class="field"
    rows="2"
    aria-label="Note"
    placeholder="Add a note"
    value={note}
    readonly={host.off}
    onfocus={() => (typing = true)}
    oninput={(e) => type(e.currentTarget.value)}
    onblur={leave}
  ></textarea>
  {#if unsaved}
    <Unsaved what="note" newer={changed ? t.note : null} off={host.off} save={() => saveNote(row.id, noteKey, wasKey, t.note)} discard={() => forget(noteKey, wasKey)} />
  {/if}

  <details class="tx-printed">
    <summary><span>What was printed</span><Icon name="down" /></summary>
    {#each t.printed as p, i (i)}
      <code>{p.text}</code>
      <span class="sub">{p.from}</span>
    {/each}
  </details>

  {#if row.way === 'transfer' || row.way === 'loan'}
    <div class="tx-why">
      <p class="sub">{paidFor ? 'This pays for card purchases already counted. It counts nowhere.' : row.way === 'transfer' ? 'Money moving between your own accounts. It counts nowhere.' : 'Inside a loan account. It counts nowhere.'}</p>
      {#if t.canUnlink}
        <button type="button" class="btn" disabled={host.off} onclick={unlink}>This was not a transfer</button>
      {/if}
    </div>
  {/if}

  {#if plan}
    <section class="tx-sec" aria-label="Bought on instalments">
      <header class="tx-ch"><h3>Bought on instalments</h3></header>
      {#each bought as { x, part } (x.id)}
        {#if x.id === row.id}
          <div class="tx-line" aria-current="true">{@render line(x.date, part, x.amount)}</div>
        {:else}
          <button type="button" class="tx-line" onclick={press(x)}>{@render line(x.date, part, x.amount)}</button>
        {/if}
      {/each}
    </section>
  {/if}

  {#if paysCards}
    <section class="tx-sec" aria-label="Cards paid">
      <header class="tx-ch"><h3>Cards paid</h3></header>
      {#each cards as c (c.id)}
        <button type="button" class="tx-line" onclick={press({ ...c, card: paidOn(c.card) })}>{@render line(c.date, c.card, c.amount)}</button>
      {/each}
      {#if waiting !== null}
        <div class="tx-line">
          <span class="grow sub">Waiting for a card statement</span>{' '}
          <span class="tx-amt muted">{rupees(waiting)}</span>
        </div>
      {/if}
    </section>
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
          <button type="button" class="tx-line" onclick={press(x)}>
            <span class="d">{dayShort(x.date)}</span>
            <span class="grow tx-cut sub">{x.account}</span>
            <span class="tx-amt" class:in={x.way === 'in'}>{x.way === 'in' || x.way === 'refund' ? '+' : ''}{rupees(x.amount)}</span>
          </button>
        {/each}
        {#if payee.entries > 6}
          <button type="button" class="link tx-all" onclick={() => all(payee.face.id!, payee.face.name)}>Show all {plural(payee.entries, 'transaction')}</button>
        {/if}
      </section>
    {:else}
      <p class="sub">This is the only payment with them.</p>
    {/if}
  {/if}
</div>
