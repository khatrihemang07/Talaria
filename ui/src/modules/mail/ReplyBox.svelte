<!-- The reply: who it goes to, and its words, the user's or AI's. -->
<script lang="ts">
  import Segmented from '../../lib/design/Segmented.svelte';
  import Switch from '../../lib/design/Switch.svelte';
  import type { BodyHost } from '../../lib/modules/types';
  import { grow } from '../../shell/grow';
  import { acts, type Conversation } from './adapter';
  import { KEEP_OWN, replyTo } from './reply';

  let { conversation, host, usual }: {
    conversation: Conversation;
    host: BodyHost;
    /** The tone chosen in Settings. */
    usual: string | undefined;
  } = $props();

  const reply = $derived(replyTo(conversation, host.draft, usual));
  const writing = $derived(conversation.writing);
  const busy = $derived(writing.state === 'busy');
  const written = $derived(conversation.written);
  const TONES = [
    { value: 'brief', label: 'Brief' },
    { value: 'neutral', label: 'Neutral' },
    { value: 'warm', label: 'Warm' },
  ];
  const field = $derived(`reply-${conversation.id}`);

  // Whoever types while a reply is written keeps the field; the reply is offered beside it.
  function typed(value: string) {
    if (busy && (!reply.byAi || reply.own === undefined)) {
      host.setDraft(reply.ownKey, value);
      host.setDraft(reply.choiceKey, KEEP_OWN);
    } else host.setDraft(reply.key, value);
  }

  function write() {
    const { own, ownKey, edited, tone, toneKey, ask } = reply;
    // An edited AI reply is the user's own words by now.
    if (own === undefined && edited !== undefined) host.setDraft(ownKey, edited);
    host.setDraft(toneKey, tone);
    // A reply asked for is shown when it comes.
    if (host.draft(reply.choiceKey) === KEEP_OWN) host.setDraft(reply.choiceKey, undefined);
    host.run({
      label: 'Write with AI',
      stays: true,
      quiet: true,
      act: () => acts.writeReply(conversation.id, tone, ask.trim()),
    });
  }
  const stop = () =>
    host.run({ label: 'Stop', stays: true, quiet: true, act: () => acts.stopWriting(conversation.id) });
  let box = $state<HTMLElement>();
  let textbox = $state<HTMLTextAreaElement>();
  /** The line for AI, its button and the field are brought above the footer while typing. */
  function reveal() {
    const scroller = box?.closest('.mbody');
    if (!box || !scroller) return;
    // Too tall to fit: its end matters, where the words go.
    box.scrollIntoView({ block: box.offsetHeight > scroller.clientHeight ? 'end' : 'nearest' });
  }
  // The room changes after the field has focus: the footer gains a line, the keyboard comes up,
  // the field grows.
  $effect(() => {
    const scroller = box?.closest('.mbody');
    if (!box || !scroller) return;
    const resized = new ResizeObserver(() => {
      if (document.activeElement === textbox) reveal();
    });
    resized.observe(box);
    resized.observe(scroller);
    return () => resized.disconnect();
  });
  const swap = () =>
    host.setDraft(reply.choiceKey, reply.byAi ? String(written?.number) : undefined);
</script>

<div class="draft" bind:this={box}>
  <div class="dh">
    <!-- Every address, so a name cannot stand for one the user did not expect. -->
    <span class="to">To {#each reply.to as person, i (i)}{i ? ', ' : ''}{person.name}{#if person.name}<span class="addr">{` <${person.address}>`}</span>{:else}{person.address}{/if}{/each}</span>
    {#if reply.canAll}
      <span class="replyall">
        <span aria-hidden="true">Reply to all</span>
        <Switch label="Reply to all" checked={reply.all} onchange={(on) => host.setDraft(reply.allKey, on ? 'yes' : undefined)} />
      </span>
    {/if}
  </div>
  {#if reply.elsewhere.length}
    <p class="elsewhere" role="status">Replies go to a different address: <b>{reply.elsewhere.join(', ')}</b></p>
  {/if}
  {#if writing.state !== 'off'}
    <div class="dh">
      <Segmented label="Reply tone" options={TONES} value={reply.tone} disabled={busy} onchange={(tone) => host.setDraft(reply.toneKey, tone)} />
    </div>
  {/if}
  {#if writing.state !== 'off' || written}
    <!-- Above the text, which grows, and one button for writing and stopping, which keeps focus. -->
    <div class="ask">
      {#if writing.state !== 'off'}
        <input
          class="field"
          autocomplete="off"
          enterkeyhint="done"
          aria-label="What should it say? Optional"
          placeholder="What should it say? (optional)"
          value={reply.ask}
          readonly={busy}
          oninput={(e) => host.setDraft(reply.askKey, e.currentTarget.value || undefined)}
        />
        <button type="button" class="btn" disabled={host.off} onclick={busy ? stop : write}>
          {busy ? 'Stop' : writing.state === 'failed' ? 'Try again' : written ? 'Write again' : 'Write with AI'}
        </button>
      {/if}
      {#if written && !busy && (!reply.byAi || reply.own !== undefined)}
        <button type="button" class="btn" onclick={swap}>{reply.byAi ? 'Use my text' : 'Use the AI reply'}</button>
      {/if}
      <span aria-live="polite">
        {#if busy}<span class="sub">Writing a reply</span>
        {:else if writing.state === 'failed'}<span class="err">{writing.reason}</span>{/if}
      </span>
    </div>
  {/if}
  <label class="label" for={field} aria-live="polite">{reply.byAi ? 'Written by AI. Edit anything.' : 'Your reply'}</label>
  <textarea
    class="field"
    rows="3"
    id={field}
    bind:this={textbox}
    onfocus={() => requestAnimationFrame(reveal)}
    value={reply.text}
    use:grow={reply.text}
    aria-invalid={host.problem?.field === field || undefined}
    oninput={(e) => {
      typed(e.currentTarget.value);
      host.clearProblem();
    }}
  ></textarea>
</div>
