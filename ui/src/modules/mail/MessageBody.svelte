<script lang="ts">
  import type { BodyHost } from '../../lib/modules/types';
  import { grow } from '../../shell/grow';
  import Segmented from '../../lib/design/Segmented.svelte';
  import type { Message, Tone } from './adapter';
  import { suggested } from './index';

  let { message, show, host }: { message: Message; show: boolean; host: BodyHost } = $props();
  const key = $derived(`mail:${message.id}`);
  const toneKey = $derived(`mail:tone:${message.id}`);
  const tone = $derived((host.draft(toneKey) as Tone | undefined) ?? message.draft?.tone ?? 'neutral');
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
</script>

<div class="mailbody">
  {#each message.body as paragraph, i (i)}<p>{paragraph}</p>{/each}
</div>
{#if message.replied}<p class="okt">You replied to this mail.</p>{/if}
{#if show}
  <div class="draft">
    <div class="dh">
      <label class="label" for={field}>{message.draft ? 'Suggested reply. Edit anything.' : 'Your reply'}</label>
      {#if message.draft}<Segmented label="Draft tone" options={TONES} value={tone} onchange={rewrite} />{/if}
    </div>
    <textarea
      class="field"
      rows="3"
      id={field}
      {value}
      use:grow={value}
      aria-invalid={host.problem?.field === field || undefined}
      oninput={(e) => {
        host.setDraft(key, e.currentTarget.value);
        host.clearProblem();
      }}
    ></textarea>
  </div>
{/if}
