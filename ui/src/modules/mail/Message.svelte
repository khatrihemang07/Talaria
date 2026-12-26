<!-- One mail of a conversation: a line until it is opened. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import type { BodyHost } from '../../lib/modules/types';
  import { acts, type Message } from './adapter';
  import MailBody from './MailBody.svelte';
  import PlainText from './PlainText.svelte';
  import { fileSize, mailWhen, nameOf } from './words';

  let {
    message,
    conversation,
    own,
    open,
    toggle,
    host,
  }: {
    message: Message;
    conversation: string;
    /** The mailbox's address. */
    own: string;
    open: boolean;
    toggle: () => void;
    host: BodyHost;
  } = $props();

  const from = $derived(message.mine ? 'You' : nameOf(message.from));
  const people = (list: Message['to']) =>
    list.map((p) => (p.address === own ? 'you' : nameOf(p))).join(', ');
  const delivery = $derived(message.delivery);
  const undo = $derived(delivery.state === 'waiting' ? host.undo(`reply:${conversation}`) : null);
  const FILE_STATE = {
    remote: '',
    fetching: 'Fetching',
    here: '',
    saved: 'Saved',
    failed: 'Failed',
  };
  const change = (label: string, act: () => { name: string; input: unknown }) =>
    host.run({ label, stays: true, act });
</script>

<article class="msg" class:open aria-label="From {from}, {mailWhen(message.at)}">
  <button type="button" class="msghead" aria-expanded={open} onclick={toggle}>
    <span class="who">{from}</span>
    {#if open}
      <span class="when">{mailWhen(message.at)}</span>
      <span class="to">to {people(message.to)}{#if message.cc.length}, cc {people(message.cc)}{/if}{#if !message.mine && message.from.name}<span class="addr">, from {message.from.address}</span>{/if}</span>
    {:else}
      <span class="snip">{message.snippet}</span>
      {#if message.files.length}<span class="mark"><Icon name="clip" /><span class="sr">Has files.</span></span>{/if}
      <span class="when">{mailWhen(message.at)}</span>
    {/if}
  </button>
  {#if open}
    {#if message.images === 'loading'}<p class="sub" role="status">Loading images</p>
    {:else if message.images === 'partly'}<p class="sub">Some images could not be loaded.</p>{/if}
    {#if message.html !== null}
      <MailBody html={message.html} dark={host.dark} />
    {:else}
      <PlainText text={message.text} />
    {/if}
    {#if message.files.length}
      <ul class="files" aria-label="Files">
        {#each message.files as file (file.id)}
          <li>
            <span class="mark"><Icon name="clip" /></span>
            <span class="name"><b>{file.name}</b><span class="sub">{fileSize(file.size)}{#if FILE_STATE[file.state.state]}{` · ${FILE_STATE[file.state.state]}`}{/if}</span></span>
          </li>
        {/each}
      </ul>
    {/if}
  {/if}
  <div aria-live="polite">
    {#if delivery.state === 'waiting'}
      <div class="delivery">
        <span>Waiting to send.</span>
        {#if undo}<button type="button" class="btn" onclick={undo}>Undo</button>{/if}
      </div>
    {:else if delivery.state === 'sending'}
      <div class="delivery"><span class="spin" aria-hidden="true"></span><span>Sending</span></div>
    {:else if delivery.state === 'failed'}
      <div class="delivery">
        <span class="err">Not sent. {delivery.reason}</span>
        <button type="button" class="btn" disabled={host.off} onclick={() => change('Try again', () => acts.sendAgain(message.id))}>Try again</button>
        <button type="button" class="btn danger" disabled={host.off} onclick={() => change('Discard', () => acts.discard(message.id))}>Discard</button>
      </div>
    {/if}
  </div>
</article>
