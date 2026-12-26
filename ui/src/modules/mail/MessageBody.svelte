<script lang="ts">
  import type { BodyHost } from '../../lib/modules/types';
  import { grow } from '../../shell/grow';
  import Segmented from '../../lib/design/Segmented.svelte';
  import { acts, type Message } from './adapter';
  import { KEEP_OWN, replyTo } from './reply';

  let { message, show, host }: { message: Message; show: boolean; host: BodyHost } = $props();
  const reply = $derived(replyTo(message, host.draft));
  const writing = $derived(message.writing);
  const busy = $derived(writing.state === 'busy');
  const TONES = [
    { value: 'brief', label: 'Brief' },
    { value: 'neutral', label: 'Neutral' },
    { value: 'warm', label: 'Warm' },
  ];
  const heading = $derived(
    reply.byAi
      ? 'Written by AI. Edit anything.'
      : message.draft && reply.own === undefined
        ? 'Suggested reply. Edit anything.'
        : 'Your reply',
  );

  // Another tone rewrites the suggested draft; what was typed comes back on Undo. What AI wrote
  // stays until it is asked again.
  function retone(next: string) {
    const { tone: was, own, ownKey, toneKey, byAi } = reply;
    if (next === was) return;
    host.setDraft(toneKey, next);
    if (byAi || !message.draft) return;
    host.setDraft(ownKey, undefined);
    if (own) {
      host.notify('Draft rewritten.', () => {
        host.setDraft(toneKey, was);
        host.setDraft(ownKey, own);
      });
    }
  }

  // Whoever types while a reply is written keeps the field; the reply is offered beside it.
  function typed(value: string) {
    if (busy && (!reply.byAi || reply.own === undefined)) {
      host.setDraft(reply.ownKey, value);
      host.setDraft(reply.choiceKey, KEEP_OWN);
    } else host.setDraft(reply.key, value);
  }

  function write() {
    const { own, ownKey, edited, tone, toneKey } = reply;
    // An edited AI reply is the user's own words by now.
    if (own === undefined && edited !== undefined) host.setDraft(ownKey, edited);
    host.setDraft(toneKey, tone);
    // A reply asked for is shown when it comes.
    if (host.draft(reply.choiceKey) === KEEP_OWN) host.setDraft(reply.choiceKey, undefined);
    host.run({
      label: 'Write with AI',
      stays: true,
      quiet: true,
      act: () => acts.writeReply(message.id, tone),
    });
  }
  const stop = () =>
    host.run({ label: 'Stop', stays: true, quiet: true, act: () => acts.stopWriting(message.id) });
  const swap = () =>
    host.setDraft(reply.choiceKey, reply.byAi ? String(message.written?.number) : undefined);

  const field = $derived(`reply-${message.id}`);
</script>

<div class="mailbody">
  {#each message.body as paragraph, i (i)}<p>{paragraph}</p>{/each}
</div>
{#if message.replied}<p class="okt">You replied to this mail.</p>{/if}
{#if show}
  <div class="draft">
    <div class="dh">
      <label class="label" for={field} aria-live="polite">{heading}</label>
      {#if message.draft || writing.state !== 'off'}<Segmented label="Draft tone" options={TONES} value={reply.tone} disabled={busy} onchange={retone} />{/if}
    </div>
    {#if writing.state !== 'off' || message.written}
      <!-- Above the text, which grows, and one button for writing and stopping, which keeps focus. -->
      <div class="ask">
        {#if writing.state !== 'off'}
          <button type="button" class="btn" onclick={busy ? stop : write}>
            {busy ? 'Stop' : writing.state === 'failed' ? 'Try again' : message.written ? 'Write again' : 'Write with AI'}
          </button>
        {/if}
        {#if message.written && !busy && (!reply.byAi || reply.own !== undefined)}
          <button type="button" class="btn" onclick={swap}>{reply.byAi ? 'Use my text' : 'Use the AI reply'}</button>
        {/if}
        <span aria-live="polite">
          {#if busy}<span class="sub">Writing a reply</span>
          {:else if writing.state === 'failed'}<span class="err">{writing.reason}</span>{/if}
        </span>
      </div>
    {/if}
    <textarea
      class="field"
      rows="3"
      id={field}
      value={reply.text}
      use:grow={reply.text}
      aria-invalid={host.problem?.field === field || undefined}
      oninput={(e) => {
        typed(e.currentTarget.value);
        host.clearProblem();
      }}
    ></textarea>
  </div>
{/if}
