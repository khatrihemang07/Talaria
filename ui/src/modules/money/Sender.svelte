<!--
  Someone who sends statements. The address leads, since it is what is approved: a name is chosen
  by whoever writes, and never stands larger than the address.
-->
<script lang="ts">
  import Switch from '../../lib/design/Switch.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import { BACK, backSaid } from './back';
  import Choices from './Choices.svelte';
  import { plural, shortMonth } from './format';
  import type { MoneyBack, MoneySender } from './types';

  let { sender, host }: { sender: MoneySender; host: ScreenHost } = $props();
  const on = $derived(sender.state === 'on');
  const month = (d: string) => `${shortMonth(d)} ${d.slice(0, 4)}`;
  const span = $derived(
    sender.from && sender.to
      ? month(sender.from) === month(sender.to)
        ? month(sender.to)
        : `${month(sender.from)} to ${month(sender.to)}`
      : '',
  );
  let row = $state<HTMLElement>();

  const decide = (use: boolean, back: MoneyBack) =>
    host.act('mail_sender', { address: sender.address, on: use, back });

  function ask(anchor: HTMLElement, value: string) {
    const title = 'How far back?';
    const props = { title, options: BACK, value, choose: (b: string) => decide(true, b as MoneyBack) };
    host.panel({ kind: 'menu', label: title, component: Choices, props }, anchor);
  }
  function toggle(use: boolean) {
    const anchor = row?.querySelector<HTMLElement>('[role="switch"]');
    if (use && anchor) ask(anchor, '');
    else void decide(false, sender.back);
  }
</script>

<div class="set tx-sender" bind:this={row}>
  <div class="l">
    <b class="tx-break">{sender.address}</b>
    <small>{sender.name}</small>
    <small>{plural(sender.mails, 'mail')}{span ? `, ${span}` : ''}</small>
    <small class="tx-break">{sender.subject}</small>
    {#if sender.withoutFile}
      <small class="tx-warn">{sender.withoutFile} of these {sender.withoutFile === 1 ? 'has' : 'have'} only a link, no file.</small>
    {/if}
    {#if on}
      <button type="button" class="link tx-back" aria-label="How far back: {backSaid(sender.back)}" aria-haspopup="dialog" disabled={host.off} onclick={(e) => ask(e.currentTarget, sender.back)}>{backSaid(sender.back)}</button>
    {/if}
  </div>
  <Switch label="Statements from {sender.address}" checked={on} disabled={host.off} onchange={toggle} />
</div>
