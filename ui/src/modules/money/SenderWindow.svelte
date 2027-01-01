<!-- One sender in full, and how far back to fetch from it: a dialog, a sheet on a phone. -->
<script lang="ts">
  import { tick, untrack } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import Tile from '../../lib/design/Tile.svelte';
  import type { PanelHost } from '../../lib/modules/types';
  import { useApp } from '../../shell/store.svelte';
  import { BACK } from './back';
  import { monthName, plural } from './format';
  import { linksOnly } from './mail-words';
  import { reading } from './reading.svelte';
  import type { MoneyBack, MoneyMail } from './types';

  let { host, address, group }: { host: PanelHost; address: string; group: string[] } = $props();
  const app = useApp();
  const asked = reading<MoneyMail>(
    () => 'mail',
    () => host.data(),
    () => host.query('mail', null),
  );
  let at = $state(untrack(() => Math.max(0, group.indexOf(address))));
  const sender = $derived(asked.value?.senders.find((s) => s.address === group[at]));
  const on = $derived(sender?.state === 'on');
  const links = $derived(!!sender && linksOnly(sender));
  /** What is picked for one not yet on: a year, until another is. */
  let picked = $state<MoneyBack>('twelve');
  const back = $derived(on ? sender!.back : picked);

  const month = (d: string) => `${monthName(d).slice(0, 3)} ${d.slice(0, 4)}`;
  const dates = $derived.by(() => {
    if (!sender?.from || !sender.to) return '';
    const [from, to] = [month(sender.from), month(sender.to)];
    return from === to ? to : `${from} to ${to}`;
  });
  const note = $derived.by(() => {
    if (!sender?.withoutFile) return '';
    if (links) return 'Never a file, only links, so there is nothing to fetch.';
    const has = sender.withoutFile === 1 ? 'has' : 'have';
    return `${sender.withoutFile} of these ${has} only a link, no file. Those are not fetched.`;
  });

  const decide = (use: boolean, back: MoneyBack) =>
    host.act('mail_sender', { address: sender!.address, on: use, back });
  /** Closed first, so that what is said of it is said on the screen below. */
  function turn(use: boolean) {
    const to = use ? back : sender!.back;
    host.close();
    void decide(use, to);
  }
  function pick(value: MoneyBack) {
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
  async function step(by: number) {
    if (!group[at + by]) return;
    at += by;
    picked = 'twelve';
    await tick();
    // At an end the button pressed is off, and would leave the keyboard nowhere.
    const focus = document.activeElement;
    if (focus === document.body || (focus as HTMLButtonElement).disabled) close?.focus();
  }
  function keys(e: KeyboardEvent) {
    if (e.defaultPrevented || e.metaKey || e.ctrlKey || e.altKey) return;
    if (e.key === 'j' || e.key === 'ArrowRight') step(1);
    else if (e.key === 'k' || e.key === 'ArrowLeft') step(-1);
  }
</script>

<svelte:window onkeydown={keys} />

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
<div class="mbody">
  <div class="mc" bind:this={box}>
    {#if !sender}
      <p class="sub" role="status">
        {asked.value ? 'That sender is not here any more.' : asked.failed ? 'That is not in the saved copy.' : 'Reading'}
      </p>
    {:else}
      <h2 class="tx-break">{#each sender.address.split(/(?<=[@.])/) as part, i (i)}{#if i}<wbr />{/if}{part}{/each}</h2>
      <p class="sub">{sender.name}{sender.arrived ? ' · New' : ''}</p>
      <dl class="dl">
        <dt>Latest subject</dt>
        <dd class="tx-break">{sender.subject}</dd>
        <dt>Mails</dt>
        <dd>{plural(sender.mails, 'mail')}</dd>
        {#if dates}
          <dt>Dates</dt>
          <dd>{dates}</dd>
        {/if}
      </dl>
      {#if note}<p class="tx-warn">{note}</p>{/if}
      {#if !links}
        <div>
          <span class="label">How far back</span>
          <div class="chips" role="radiogroup" tabindex="-1" aria-label="How far back" onkeydown={arrows}>
            {#each BACK as b (b.value)}
              <button type="button" class="chip" role="radio" aria-checked={back === b.value} tabindex={back === b.value ? 0 : -1} data-back={b.value} disabled={host.off} onclick={() => pick(b.value)}>
                {#if back === b.value}<Icon name="check" />{/if}{b.label}
              </button>
            {/each}
          </div>
        </div>
      {/if}
    {/if}
  </div>
</div>
{#if sender}
  <footer class="mf">
    {#if on}
      <button type="button" class="btn primary" onclick={() => host.close()}>Done</button>
      <button type="button" class="btn" disabled={host.off} onclick={() => turn(false)}>Turn off</button>
    {:else}
      {#if !links}
        <button type="button" class="btn primary" disabled={host.off} onclick={() => turn(true)}>Turn on</button>
      {/if}
      <button type="button" class="btn" onclick={() => host.close()}>Close</button>
    {/if}
  </footer>
{/if}
