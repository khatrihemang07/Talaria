<!-- What was said about a job, and the box for saying more where a message can be taken. -->
<script lang="ts">
  import type { BodyHost } from '../../lib/modules/types';
  import { grow } from '../../shell/grow';
  import { acts } from './adapter';
  import { tellKey } from './stops';
  import type { ApplyJob } from './types';
  import { when } from './words';

  let { job, host, latest = 0 }: { job: ApplyJob; host: BodyHost; latest?: number } = $props();

  const row = $derived(job.row);
  const key = $derived(tellKey(row.id));
  const text = $derived(host.draft(key) ?? '');
  /** A message goes to a job that stopped, by itself or by the user. */
  const allowed = $derived(row.state === 'stopped' || row.again);
  const shown = $derived(latest ? job.messages.slice(-latest) : job.messages);
  let problem = $state('');
  let sending = $state(false);

  async function send() {
    if (sending || host.off) return;
    if (!text.trim()) {
      problem = 'Say what it should know or do.';
      return document.getElementById(key)?.focus();
    }
    sending = true;
    const { name, input } = acts.tell(row.id, text.trim());
    if (await host.screen.act(name, input)) host.setDraft(key, undefined);
    sending = false;
  }
  function keyed(e: KeyboardEvent) {
    if (e.key !== 'Enter' || e.shiftKey || e.isComposing) return;
    // On a phone Return is a new line; ⌘Return sends everywhere.
    if (host.screen.phone && !e.metaKey && !e.ctrlKey) return;
    e.preventDefault();
    e.stopPropagation();
    void send();
  }
</script>

<div class="messages">
  {#if shown.length}
    <ol class="chat">
      {#each shown as m, i (i)}
        <li class:you={m.you}><span class="who">{m.you ? 'You' : 'Talaria'} · {when(m.at, host.screen.now.date)}</span><p class="sel">{m.text}</p></li>
      {/each}
    </ol>
  {/if}
  {#if allowed}
    <div class="compose">
      <textarea class="field" id={key} rows="2" aria-label="Message" placeholder="Tell it what to do about this job" value={text} use:grow={text} aria-invalid={problem ? true : undefined} oninput={(e) => { problem = ''; host.setDraft(key, e.currentTarget.value || undefined); }} onkeydown={keyed}></textarea>
      <button type="button" class="btn" disabled={host.off || sending} onclick={send}>Send</button>
    </div>
    {#if problem}<p class="err" role="alert">{problem}</p>{/if}
  {:else}
    <p class="sub">A message can be sent once the job has stopped.</p>
  {/if}
</div>
