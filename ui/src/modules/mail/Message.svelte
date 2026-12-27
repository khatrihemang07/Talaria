<!-- One mail of a conversation: a line until it is opened. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import type { BodyHost } from '../../lib/modules/types';
  import { acts, type Conversation, type Message, undoOf } from './adapter';
  import { isNew, NEW, putBack } from './edit';
  import Addresses from './Addresses.svelte';
  import Face from './Face.svelte';
  import Files from './Files.svelte';
  import MailBody from './MailBody.svelte';
  import PlainText from './PlainText.svelte';
  import { mailWhen, nameOf } from './words';

  let {
    message,
    thread,
    own,
    open,
    toggle,
    host,
    person = false,
  }: {
    message: Message;
    thread: Conversation;
    /** The mailbox's address. */
    own: string;
    open: boolean;
    toggle: () => void;
    host: BodyHost;
    /** A person wrote it: their mark is round. */
    person?: boolean;
  } = $props();

  const when = $derived(mailWhen(message.at, new Date(`${host.screen.now.date}T12:00`)));
  const from = $derived(message.mine ? 'You' : nameOf(message.from));
  const people = (list: Message['to']) =>
    list.map((p) => (p.address === own ? 'you' : nameOf(p))).join(', ');
  const delivery = $derived(message.delivery);
  /** One at a time: taking back and putting back both ask the Mac something. */
  let working = $state(false);
  async function edit(takeBack = false) {
    if (working) return;
    working = true;
    // Held while the mail is still here to read, whatever the screen does meanwhile.
    const [c, m] = [thread, message];
    const ask = host.module();
    const drafts = { get: host.draft, set: host.setDraft };
    try {
      if (takeBack && !(await host.undo(undoOf(m.id)))) return;
      let filled = true;
      try {
        filled = await putBack(drafts, ask.act, c, m);
      } catch (error) {
        // The words are in the box already; only the copy may remain.
        host.notify(error instanceof Error ? error.message : 'That could not be done.');
      }
      if (!filled) host.notify('Finish or clear the mail you are writing first.');
      else if (isNew(c, m)) host.run({ label: 'Edit', open: { module: 'mail', id: NEW } });
      else host.run({ label: 'Edit', run: () => {}, focus: `reply-${c.id}` });
    } finally {
      working = false;
    }
  }
  const change = (label: string, act: () => { name: string; input: unknown }) =>
    host.run({ label, stays: true, act });
  // Discarding the only mail takes its conversation: the next item takes its place.
  const discard = () =>
    host.run({
      label: 'Discard',
      stays: thread.messages.length > 1,
      act: () => acts.discard(message.id),
    });
</script>

<article class="msg" class:open aria-label="From {from}, {when}">
  <button type="button" class="msghead" aria-expanded={open} onclick={toggle}>
    <span class="pic"><Face who={from} person={message.mine || person} size={open ? 32 : 24} /></span>
    <span class="who">{from}</span>
    {#if open}
      <span class="when">{when}</span>
      <span class="to">to {people(message.to)}{#if message.cc.length}, cc {people(message.cc)}{/if}{#if !message.mine && message.from.name}<span class="addr">, from {message.from.address}</span>{/if}</span>
    {:else}
      <span class="snip">{message.snippet}</span>
      {#if message.files.length}<span class="mark"><Icon name="clip" /><span class="sr">Has files.</span></span>{/if}
      <span class="when">{when}</span>
    {/if}
  </button>
  {#if open}
    {#if message.html !== null}
      <MailBody id={message.id} html={message.html} text={message.text} view={host} loading={message.images === 'loading'} />
    {:else}
      <PlainText text={message.text} {host} />
    {/if}
    {#if message.images === 'loading'}<p class="sr" role="status">Loading images</p>
    {:else if message.images === 'partly'}<p class="sub">Some images could not be loaded.</p>{/if}
    {#if message.files.length}<Files {message} conversation={thread.id} {host} />{/if}
  {/if}
  <div aria-live="polite">
    {#if delivery.state === 'waiting'}
      <div class="delivery">
        <span>Waiting to send.</span>
        <button type="button" class="btn" disabled={host.off || working} onclick={() => edit(true)}>Undo</button>
      </div>
    {:else if delivery.state === 'queued'}
      <div class="delivery"><span>{delivery.reason}</span></div>
    {:else if delivery.state === 'held'}
      <div class="delivery">
        <span class="said">Not sent. You took it back.</span>
        <Addresses people={[...message.to, ...message.cc]} />
        <button type="button" class="btn" disabled={host.off} onclick={() => change('Send', () => acts.sendAgain(message.id))}>Send</button>
        <button type="button" class="btn" disabled={host.off || working} onclick={() => edit()}>Edit</button>
        <button type="button" class="btn danger" disabled={host.off} onclick={discard}>Discard</button>
      </div>
    {:else if delivery.state === 'sending'}
      <div class="delivery"><span class="spin" aria-hidden="true"></span><span>Sending</span></div>
    {:else if delivery.state === 'failed'}
      <div class="delivery">
        <!-- The engine cannot always tell; saying "Not sent" then would invite sending it twice. -->
        <span class="err said">{delivery.reason.startsWith('This may not') ? '' : 'Not sent. '}{delivery.reason}</span>
        <Addresses people={[...message.to, ...message.cc]} />
        <button type="button" class="btn" disabled={host.off} onclick={() => change('Try again', () => acts.sendAgain(message.id))}>Try again</button>
        <button type="button" class="btn" disabled={host.off || working} onclick={() => edit()}>Edit</button>
        <button type="button" class="btn danger" disabled={host.off} onclick={discard}>Discard</button>
      </div>
    {/if}
  </div>
</article>
