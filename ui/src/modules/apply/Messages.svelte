<!-- What was said about a job, and the box for saying more. -->
<script lang="ts">
  import { tick, untrack } from 'svelte';
  import type { BodyHost } from '../../lib/modules/types';
  import { scrollerOf } from '../../shell/caret';
  import { grow } from '../../shell/grow';
  import { acts, type ApplyData } from './adapter';
  import { tabKey, tellKey } from './stops';
  import type { ApplyJob } from './types';
  import { when } from './words';

  let { job, host, latest = 0 }: { job: ApplyJob; host: BodyHost; latest?: number } = $props();

  const row = $derived(job.row);
  const key = $derived(tellKey(row.id));
  const text = $derived(host.draft(key) ?? '');
  const shown = $derived(latest ? job.messages.slice(-latest) : job.messages);
  /** Where the first one shown stands among them all, so that each keeps its own place. */
  const first = $derived(job.messages.length - shown.length);
  let problem = $state('');
  let sending = $state(false);
  let root: HTMLElement;

  /** A question that can still be answered, else the choices that can still change something. */
  const choices = $derived.by(() => {
    if (job.reading) return [];
    if (job.messages.some((m) => m.asks)) return ['Yes', 'No'];
    if (row.state !== 'ready' && row.state !== 'queued') return [];
    const usual = host.screen.data<ApplyData>()?.profile?.resumes.find((r) => r.usual);
    return [
      ...(row.review ? [] : ['Ask me before you submit']),
      ...(usual && (row.tailor || row.resume !== usual.id) ? ['Use my general resume'] : []),
    ];
  });

  async function tell(words: string) {
    if (sending || host.off) return false;
    sending = true;
    const { name, input } = acts.tell(row.id, words);
    const sent = await host.screen.act(name, input);
    sending = false;
    return sent;
  }
  async function send() {
    if (sending || host.off) return;
    const typed = text;
    if (!typed.trim()) {
      problem = 'Say what it should know or do.';
      return document.getElementById(key)?.focus();
    }
    // What was typed while it was on its way stays.
    if ((await tell(typed.trim())) && host.draft(key) === typed) host.setDraft(key, undefined);
  }
  async function choose(words: string) {
    if (!(await tell(words))) return;
    await tick();
    // The button pressed may be gone: the focus stays with the talk, and a phone's keyboard down.
    if (root?.isConnected && document.activeElement === document.body)
      (host.screen.phone ? root : document.getElementById(key))?.focus({ preventScroll: true });
  }
  function keyed(e: KeyboardEvent) {
    if (e.key !== 'Enter' || e.shiftKey || e.isComposing) return;
    // On a phone Return is a new line; ⌘Return sends everywhere.
    if (host.screen.phone && !e.metaKey && !e.ctrlKey) return;
    e.preventDefault();
    e.stopPropagation();
    void send();
  }

  /*
   * A new line keeps the end of the talk in sight, unless the user has scrolled away from it: so
   * whether it was in sight is asked before the line is drawn.
   */
  const newest = $derived(`${job.messages.length} ${job.reading} ${job.messages.at(-1)?.text ?? ''}`);
  let follow = false;
  $effect.pre(() => {
    void newest;
    untrack(() => {
      const scroller = root && scrollerOf(root);
      if (!scroller) return void (follow = false);
      const view = scroller.getBoundingClientRect();
      const end = root.getBoundingClientRect().bottom;
      follow = end > view.top && end <= view.bottom + 40;
    });
  });
  $effect(() => {
    void newest;
    if (!follow) return;
    const scroller = scrollerOf(root);
    if (!scroller) return;
    const past = root.getBoundingClientRect().bottom - scroller.getBoundingClientRect().bottom;
    if (past > 0) scroller.scrollTop += past;
  });
</script>

<div class="messages" bind:this={root} tabindex="-1">
  {#if latest && first > 0}
    <button type="button" class="link earlier" onclick={() => host.run({ label: 'All messages', page: { module: 'apply', id: row.id }, run: () => host.setDraft(tabKey(row.id), 'messages') })}>All {job.messages.length} messages</button>
  {/if}
  <!-- Stands even when empty: only what is added to a log that is there is read out. -->
  <div role="log" aria-label="What was said">
    {#if shown.length}
      <ol class="chat">
        {#each shown as m, i (first + i)}
          <li class:you={m.you}><span class="who">{m.you ? 'You' : 'Talaria'} · {when(m.at, host.screen.now.date)}</span><p class="sel">{m.text}</p></li>
        {/each}
      </ol>
    {/if}
  </div>
  <p class="sub reading" role="status">{job.reading ? 'Reading your message' : ''}</p>
  <div class="compose">
    <textarea class="field" id={key} rows="2" aria-label="Message" placeholder={row.state === 'running' ? 'Tell it something before its next step' : 'Tell Talaria what to do about this job'} value={text} use:grow={text} aria-invalid={problem ? true : undefined} oninput={(e) => { problem = ''; host.setDraft(key, e.currentTarget.value || undefined); }} onkeydown={keyed}></textarea>
    <button type="button" class="btn" disabled={host.off || sending} onclick={send}>Send</button>
  </div>
  {#if problem}<p class="err" role="alert">{problem}</p>{/if}
  {#if choices.length}
    <div class="suggest" role="group" aria-label="Suggestions">
      {#each choices as c (c)}
        <button type="button" class="chip" disabled={host.off || sending} onclick={() => choose(c)}>{c}</button>
      {/each}
    </div>
  {/if}
</div>
