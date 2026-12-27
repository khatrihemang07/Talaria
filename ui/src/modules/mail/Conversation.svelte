<script lang="ts">
  import { untrack } from 'svelte';
  import { openLink } from '../../lib/client/open-link';
  import type { BodyHost, ItemRead } from '../../lib/modules/types';
  import { allItems, type Conversation, type MailData } from './adapter';
  import Message from './Message.svelte';
  import ReplyBox from './ReplyBox.svelte';

  let {
    read,
    own,
    reply,
    usual,
    host,
  }: {
    read: ItemRead<Conversation>;
    /** The mailbox's address. */
    own: string;
    /** Show the reply box. */
    reply: boolean;
    usual: string | undefined;
    host: BodyHost;
  } = $props();

  const conversation = $derived(read.value);
  // The row knows whether a person wrote; a conversation read by itself does not say.
  const person = $derived(!!allItems(host.screen.data<MailData>()).find((i) => i.id === conversation?.id)?.person);
  let open = $state<Record<string, boolean>>({});
  const seen = new Set<string>();
  // The newest mail opens, and what has not gone. What the user opened or closed stays so.
  $effect.pre(() => {
    const messages = conversation?.messages ?? [];
    untrack(() => {
      // With a reply still on its way, the mail it answers stays open above it.
      const newest = messages.filter((m) => m.delivery.state === 'sent').at(-1);
      messages.forEach((m, i) => {
        if (seen.has(m.id)) return;
        seen.add(m.id);
        const unsent = m.delivery.state !== 'sent';
        if (i === messages.length - 1 || unsent || m === newest) open[m.id] = true;
      });
    });
  });
</script>

{#if conversation}
  <div class="thread mailitem">
    {#each conversation.messages as message (message.id)}
      <Message {message} thread={conversation} {own} {host} {person} open={!!open[message.id]} toggle={() => (open[message.id] = !open[message.id])} />
    {/each}
  </div>
  {#if conversation.gmailUrl && conversation.messages.some((m) => m.delivery.state === 'sent')}
    <button type="button" class="link gmail" onclick={() => openLink(conversation.gmailUrl)}>Open in Gmail</button>
  {/if}
  {#if reply}<ReplyBox {conversation} {host} {usual} />{/if}
{:else if read.state === 'missing'}
  <p class="sub mailitem" role="status">That mail is no longer here.</p>
{:else if read.state === 'offline'}
  <p class="sub mailitem" role="status">That mail is not in the saved copy.</p>
{:else if read.state === 'failed'}
  <p class="err" role="alert">{read.reason}</p>
{:else}
  <p class="sub mailitem" role="status">Reading</p>
{/if}
