<!--
  Someone who sends statements. The address leads, since it is what is approved: a name is chosen
  by whoever writes, and never stands larger than the address.
-->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import Switch from '../../lib/design/Switch.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import { pressSwitch } from '../../settings/press-switch';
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

  const far = $derived(backSaid(sender.back));
  const decide = (use: boolean, back: MoneyBack) =>
    host.act('mail_sender', { address: sender.address, on: use, back });

  function ask(anchor: HTMLElement, value: string) {
    const title = 'How far back?';
    // What is already so is not sent: the engine would refuse it.
    const choose = (b: string) => b === value || decide(true, b as MoneyBack);
    const props = { title, options: BACK, value, choose };
    host.panel({ kind: 'menu', label: title, component: Choices, props }, anchor);
  }
  function toggle(use: boolean) {
    const anchor = row?.querySelector<HTMLElement>('[role="switch"]');
    if (use && anchor) ask(anchor, '');
    else void decide(false, sender.back);
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="set tx-sender" bind:this={row} onclick={pressSwitch}>
  <div class="l">
    <b class="tx-break">{#each sender.address.split(/(?<=[@.])/) as part, i (i)}{#if i}<wbr />{/if}{part}{/each}</b>
    {#if sender.arrived}<small class="tx-new">New</small>{/if}
    <small>{sender.name}</small>
    <small>{plural(sender.mails, 'mail')}{span ? `, ${span}` : ''}</small>
    <small class="tx-break">{sender.subject}</small>
    {#if sender.withoutFile}
      <small class="tx-warn">{sender.withoutFile >= sender.mails ? 'Never a file, so there is nothing to fetch.' : `${sender.withoutFile} of these ${sender.withoutFile === 1 ? 'has' : 'have'} only a link, no file.`}</small>
    {/if}
  </div>
  {#if sender.state !== 'new' || sender.withoutFile < sender.mails}
    <Switch label="Statements from {sender.address}" checked={on} disabled={host.off} onchange={toggle} />
  {/if}
</div>
{#if on}
  <button type="button" class="set fact tx-far" aria-label="How far back: {far}" aria-haspopup="dialog" disabled={host.off} onclick={(e) => ask(e.currentTarget, sender.back)}>
    <span class="l"><b>How far back</b><small>{far}</small></span>
    <span class="chev"><Icon name="chevron" /></span>
  </button>
{/if}
