<script lang="ts">
  import type { BodyHost } from '../../lib/modules/types';
  import { grow } from '../../shell/grow';
  import type { Message } from './adapter';

  let { message, show, host }: { message: Message; show: boolean; host: BodyHost } = $props();
  const key = $derived(`mail:${message.id}`);
  const value = $derived(host.draft(key) ?? message.draft ?? '');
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
