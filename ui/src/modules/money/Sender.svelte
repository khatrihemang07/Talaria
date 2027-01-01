<!--
  Someone who sends statements, in two lines. The address leads, since it is what is approved: a
  name is chosen by whoever writes. The row opens its window; the switch stands apart.
-->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import Switch from '../../lib/design/Switch.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import { BACK } from './back';
  import Choices from './Choices.svelte';
  import { lastSaid, linksOnly } from './mail-words';
  import SenderWindow from './SenderWindow.svelte';
  import type { MoneyBack, MoneySender } from './types';

  let {
    sender,
    group,
    host,
    deciding,
    shown,
  }: {
    sender: MoneySender;
    /** The addresses of its group, for stepping through them in the window. */
    group: string[];
    host: ScreenHost;
    /** Sends a decision, and keeps the keyboard with the row it moves. */
    deciding: (
      address: string,
      on: boolean,
      keyboard: boolean,
      send: () => Promise<boolean>,
    ) => void;
    /** Which sender the window shows. */
    shown: (address: string) => void;
  } = $props();
  const on = $derived(sender.state === 'on');

  /** A press from the keyboard counts no clicks. */
  let keyboard = false;
  const decide = (use: boolean, back: MoneyBack) =>
    deciding(sender.address, use, keyboard, () =>
      host.act('mail_sender', { address: sender.address, on: use, back }),
    );

  function toggle(use: boolean, anchor: HTMLElement | null) {
    if (!use) return decide(false, sender.back);
    const title = 'How far back?';
    const choose = (b: string) => decide(true, b as MoneyBack);
    const props = { title, options: BACK, value: '', choose };
    host.panel({ kind: 'menu', label: title, component: Choices, props }, anchor);
  }
  function open() {
    const props = { address: sender.address, group, deciding, shown };
    host.panel({ kind: 'modal', label: sender.address, component: SenderWindow, props });
  }
  let row = $state<HTMLElement>();
</script>

<div class="set tx-sender" data-address={sender.address} bind:this={row} onclickcapture={(e) => (keyboard = e.detail === 0)}>
  <button type="button" class="tx-open" aria-haspopup="dialog" onclick={open}>
    <span class="l">
      <b class="tx-break">{#each sender.address.split(/(?<=[@.])/) as part, i (i)}{#if i}<wbr />{/if}{part}{/each}</b>
      <small>{#if sender.arrived}<span class="tx-new">New</span>{' · '}{/if}{lastSaid(sender, host.now.date)}</small>
    </span>
    <span class="chev"><Icon name="chevron" /></span>
  </button>
  {#if !linksOnly(sender)}
    <Switch label="Statements from {sender.address}" checked={on} disabled={host.off} onchange={(use) => toggle(use, row?.querySelector<HTMLElement>('[role="switch"]') ?? null)} />
  {/if}
</div>
