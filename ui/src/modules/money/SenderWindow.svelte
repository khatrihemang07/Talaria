<!-- One sender in full, and how far back to fetch from it: a dialog, a sheet on a phone. -->
<script lang="ts">
  import { tick, untrack } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import Tile from '../../lib/design/Tile.svelte';
  import type { PanelHost } from '../../lib/modules/types';
  import { useApp } from '../../shell/store.svelte';
  import { PageTurner } from '../../shell/turn.svelte';
  import { BACK } from './back';
  import { monthName, plural } from './format';
  import { linksOnly } from './mail-words';
  import { reading } from './reading.svelte';
  import type { MoneyBack, MoneyMail, MoneySender } from './types';

  let {
    host,
    address,
    group,
    deciding,
    shown,
  }: {
    host: PanelHost;
    address: string;
    group: string[];
    deciding: (
      address: string,
      on: boolean,
      keyboard: boolean,
      send: () => Promise<boolean>,
    ) => void;
    shown: (address: string) => void;
  } = $props();
  const app = useApp();
  const asked = reading<MoneyMail>(
    () => 'mail',
    () => host.data(),
    () => host.query('mail', null),
  );
  let at = $state(untrack(() => Math.max(0, group.indexOf(address))));
  const found = (address: string) => asked.value?.senders.find((s) => s.address === address);
  const sender = $derived(found(group[at]!));
  const on = $derived(sender?.state === 'on');
  const links = $derived(!!sender && linksOnly(sender));
  /** What is picked for one not yet on: a year, until another is. */
  let picked = $state<MoneyBack>('twelve');
  const back = $derived(on ? sender!.back : picked);

  const month = (d: string) => `${monthName(d).slice(0, 3)} ${d.slice(0, 4)}`;
  function dates(s: MoneySender) {
    if (!s.from || !s.to) return '';
    const [from, to] = [month(s.from), month(s.to)];
    return from === to ? to : `${from} to ${to}`;
  }
  function note(s: MoneySender) {
    if (!s.withoutFile) return '';
    if (linksOnly(s)) return 'Never a file, only links, so there is nothing to fetch.';
    const has = s.withoutFile === 1 ? 'has' : 'have';
    return `${s.withoutFile} of these ${has} only a link, no file. Those are not fetched.`;
  }

  const decide = (use: boolean, back: MoneyBack) =>
    host.act('mail_sender', { address: sender!.address, on: use, back });
  $effect(() => shown(group[at]!));
  // Stepping shows another sender: the window is named for the one in it.
  $effect(() => {
    const shownNow = group[at]!;
    box?.closest('[role="dialog"]')?.setAttribute('aria-label', shownNow);
  });
  /** Closed first, so that what is said of it is said on the screen below. */
  function turn(use: boolean, e: MouseEvent) {
    if (turning) return;
    const to = use ? back : sender!.back;
    const from = sender!.address;
    host.close();
    deciding(from, use, e.detail === 0, () =>
      host.act('mail_sender', { address: from, on: use, back: to }),
    );
  }
  function pick(value: MoneyBack) {
    if (turning) return;
    if (!on) picked = value;
    // What is already so is not sent: the engine would refuse it.
    else if (value !== sender!.back) void decide(true, value);
  }

  let box = $state<HTMLElement>();
  async function arrows(e: KeyboardEvent) {
    const by = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key];
    if (!by) return;
    e.preventDefault();
    e.stopPropagation();
    const next = BACK[(BACK.findIndex((b) => b.value === back) + by + BACK.length) % BACK.length]!;
    pick(next.value);
    await tick();
    box?.querySelector<HTMLElement>(`[data-back="${next.value}"]`)?.focus();
  }
  let close = $state<HTMLButtonElement>();
  function show(by: number) {
    at += by;
    picked = 'twelve';
  }

  // On a phone a finger turns through the group, as through the items of the item dialog.
  let turning = false;
  const turner = new PageTurner({
    get queue() {
      return { keys: group, at };
    },
    get turning() {
      return turning;
    },
    set turning(value) {
      turning = value;
      // The turn took the keyboard: it comes back to the window.
      if (!value)
        queueMicrotask(() => {
          if (document.activeElement === document.body)
            box?.closest<HTMLElement>('.dialog')?.focus({ preventScroll: true });
        });
    },
    step: show,
  });
  $effect(() => {
    host.pages(turner);
    return () => host.pages(undefined);
  });

  async function step(by: number) {
    if (turning || !group[at + by]) return;
    const chip = document.activeElement?.getAttribute('role') === 'radio';
    show(by);
    await tick();
    const focus = document.activeElement;
    // A chip that kept the keyboard would look picked beside the one that is.
    if (chip) (box?.querySelector<HTMLElement>('[role="radio"][aria-checked="true"]:enabled') ?? close)?.focus();
    // At an end the button pressed is off, and would leave the keyboard nowhere.
    else if (focus === document.body || (focus as HTMLButtonElement).disabled) close?.focus();
  }
  function keys(e: KeyboardEvent) {
    if (e.defaultPrevented || e.metaKey || e.ctrlKey || e.altKey) return;
    if (e.key === 'j' || e.key === 'ArrowRight') step(1);
    else if (e.key === 'k' || e.key === 'ArrowLeft') step(-1);
  }
</script>

<svelte:window onkeydown={keys} />

<!-- One sender: the one shown, or one beside it while a finger turns to it. -->
{#snippet face(s: MoneySender, chosen: MoneyBack)}
  <h2 class="tx-break">{#each s.address.split(/(?<=[@.])/) as part, i (i)}{#if i}<wbr />{/if}{part}{/each}</h2>
  <p class="sub">{s.name}{s.arrived ? ' · New' : ''}</p>
  <dl class="dl">
    <dt>Latest subject</dt>
    <dd class="tx-break">{s.subject}</dd>
    <dt>Mails</dt>
    <dd>{plural(s.mails, 'mail')}</dd>
    {#if dates(s)}
      <dt>Dates</dt>
      <dd>{dates(s)}</dd>
    {/if}
  </dl>
  {#if note(s)}<p class="tx-warn">{note(s)}</p>{/if}
  {#if !linksOnly(s)}
    <div>
      <span class="label">How far back</span>
      <div class="chips" role="radiogroup" tabindex="-1" aria-label="How far back" onkeydown={arrows}>
        {#each BACK as b (b.value)}
          <button type="button" class="chip" role="radio" aria-checked={chosen === b.value} tabindex={chosen === b.value ? 0 : -1} data-back={b.value} disabled={host.off} onclick={() => pick(b.value)}>
            {#if chosen === b.value}<Icon name="check" />{/if}{b.label}
          </button>
        {/each}
      </div>
    </div>
  {/if}
{/snippet}

<header class="mh">
  <Tile icon={app.ui('money')?.icon ?? 'gear'} tint={app.ui('money')?.tint ?? 'grey'} />
  <b>{app.nameOf('money')}</b>
  <span class="pos" aria-live="polite">{group.length > 1 ? `${at + 1} of ${group.length}` : ''}</span>
  {#if group.length > 1}
    <button type="button" class={host.phone ? 'sr' : 'ibtn'} tabindex={host.phone ? -1 : undefined} aria-label="Previous sender" title="Previous (K)" disabled={at === 0} onclick={() => step(-1)}><Icon name="back" /></button>
    <button type="button" class={host.phone ? 'sr' : 'ibtn'} tabindex={host.phone ? -1 : undefined} aria-label="Next sender" title="Next (J)" disabled={at === group.length - 1} onclick={() => step(1)}><Icon name="chevron" /></button>
  {/if}
  <button type="button" class="ibtn" aria-label="Close" title="Close (Esc)" data-first bind:this={close} onclick={() => host.close()}><Icon name="close" /></button>
</header>
<div class="pages">
  <div class="track" bind:this={turner.track}>
    <div class="mbody">
      <div class="mc" bind:this={box}>
        {#if !sender}
          <p class="sub" role="status">
            {asked.value ? 'That sender is not here any more.' : asked.failed ? 'That is not in the saved copy.' : 'Reading'}
          </p>
        {:else}
          {@render face(sender, back)}
        {/if}
      </div>
    </div>
    {#each turner.beside as page (page.key)}
      {@const near = found(page.key)}
      {#if near}
        <div class="mbody near" class:prev={page.by < 0} inert>
          <div class="mc">{@render face(near, near.state === 'on' ? near.back : 'twelve')}</div>
        </div>
      {/if}
    {/each}
  </div>
</div>
{#if sender}
  <footer class="mf">
    {#if on}
      <button type="button" class="btn primary" onclick={() => host.close()}>Done</button>
      <button type="button" class="btn" disabled={host.off} onclick={(e) => turn(false, e)}>Turn off</button>
    {:else}
      {#if !links}
        <button type="button" class="btn primary" disabled={host.off} onclick={(e) => turn(true, e)}>Turn on</button>
      {/if}
      <button type="button" class="btn" onclick={() => host.close()}>Close</button>
    {/if}
  </footer>
{/if}
