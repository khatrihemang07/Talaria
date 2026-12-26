<script lang="ts">
  import type { BodyHost } from '../../lib/modules/types';
  import { grow } from '../../shell/grow';
  import Segmented from '../../lib/design/Segmented.svelte';
  import { acts, type Message, type Tone } from './adapter';
  import { suggested, toneOf, written } from './index';

  let { message, show, host }: { message: Message; show: boolean; host: BodyHost } = $props();
  const key = $derived(`mail:${message.id}`);
  const toneKey = $derived(`mail:tone:${message.id}`);
  const tone = $derived(toneOf(message, host.draft(toneKey)));
  const value = $derived(host.draft(key) ?? suggested(message, tone));
  const TONES = [
    { value: 'brief', label: 'Brief' },
    { value: 'neutral', label: 'Neutral' },
    { value: 'warm', label: 'Warm' },
  ];

  // Another tone rewrites the draft; what was typed comes back on Undo.
  function rewrite(next: string) {
    if (next === tone) return;
    const was = tone;
    const text = host.draft(key);
    host.setDraft(toneKey, next);
    host.setDraft(key, undefined);
    if (text) {
      host.notify('Draft rewritten.', () => {
        host.setDraft(toneKey, was);
        host.setDraft(key, text);
      });
    }
  }
  const field = $derived(`reply-${message.id}`);

  const writing = $derived(message.writing);
  const busy = $derived(writing.state === 'busy');
  const heading = $derived(
    written(message, tone) !== undefined
      ? 'Written by AI. Edit anything.'
      : message.draft
        ? 'Suggested reply. Edit anything.'
        : 'Your reply',
  );
  // What was typed makes way for the new reply, and is kept until the mail is finished with. A
  // message with Undo would not do: the next message takes its place.
  const asideKey = $derived(`mail:aside:${message.id}`);
  const aside = $derived<string[]>(JSON.parse(host.draft(asideKey) ?? '[]'));
  const keepAside = (texts: string[]) =>
    host.setDraft(asideKey, texts.length ? JSON.stringify(texts) : undefined);
  function write() {
    const text = host.draft(key);
    if (text?.trim()) keepAside([...aside, text]);
    host.setDraft(toneKey, tone);
    host.setDraft(key, undefined);
    host.clearProblem();
    host.run({ label: 'Write with AI', stays: true, act: () => acts.writeReply(message.id, tone) });
  }
  function bringBack() {
    host.setDraft(key, aside.at(-1));
    keepAside(aside.slice(0, -1));
  }
  const stop = () =>
    host.run({ label: 'Stop', stays: true, act: () => acts.stopWriting(message.id) });
</script>

<div class="mailbody">
  {#each message.body as paragraph, i (i)}<p>{paragraph}</p>{/each}
</div>
{#if message.replied}<p class="okt">You replied to this mail.</p>{/if}
{#if show}
  <div class="draft">
    <div class="dh">
      <label class="label" for={field}>{heading}</label>
      {#if message.draft || writing.state !== 'off'}<Segmented label="Draft tone" options={TONES} value={tone} onchange={rewrite} />{/if}
    </div>
    <textarea
      class="field"
      rows="3"
      id={field}
      {value}
      readonly={busy}
      use:grow={value}
      aria-invalid={host.problem?.field === field || undefined}
      oninput={(e) => {
        host.setDraft(key, e.currentTarget.value);
        host.clearProblem();
      }}
    ></textarea>
    {#if writing.state !== 'off' || aside.length}
      <div class="ask">
        {#if busy}
          <button type="button" class="btn" onclick={stop}>Stop</button>
        {:else}
          {#if writing.state !== 'off'}<button type="button" class="btn" onclick={write}>
            {writing.state === 'done' ? 'Write again' : writing.state === 'failed' ? 'Try again' : 'Write with AI'}
          </button>{/if}
          {#if aside.length}
            <button type="button" class="btn" onclick={bringBack}>Bring back my text</button>
          {/if}
        {/if}
        <span aria-live="polite">
          {#if busy}<span class="sub">Writing a reply</span>
          {:else if writing.state === 'failed'}<span class="err">{writing.reason}</span>{/if}
        </span>
      </div>
    {/if}
  </div>
{/if}
