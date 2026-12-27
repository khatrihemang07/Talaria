<!-- One job: what is happening or why it stopped, then what was answered and seen. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import { useApp } from '../../shell/store.svelte';
  import type { BodyHost, ItemRead } from '../../lib/modules/types';
  import { acts } from './adapter';
  import Answers from './Answers.svelte';
  import Pictures from './Pictures.svelte';
  import QuestionList from './QuestionList.svelte';
  import { picked, pickedDraft, pickKey, tellKey } from './stops';
  import type { ApplyJob } from './types';
  import { grow } from '../../shell/grow';
  import { saysMore, STATES, STOPS, when } from './words';

  let {
    read,
    canOpen,
    host,
  }: { read: ItemRead<ApplyJob>; canOpen: boolean; host: BodyHost } = $props();

  const app = useApp();
  // The engine asks nothing of the system there, so a press would do nothing.
  const sandbox = $derived(!!app.engine?.sandbox);
  const job = $derived(read.state === 'missing' ? undefined : read.value);
  const row = $derived(job?.row);
  const stop = $derived(row?.stop ?? null);
  const review = $derived(stop === 'review');
  const rivals = $derived(job ? [job.row, ...job.rivals] : []);
  const keep = $derived(job ? picked(host.draft(pickKey(job.row.id))) : []);
  const tell = $derived(job ? (host.draft(tellKey(job.row.id)) ?? '') : '');
  const invalid = (field: string) => (host.problem?.field === field ? host.problem.message : '');

  /** Applied, or stopped for good: there is nothing left to drop. */
  const over = $derived(!!row && (row.state === 'applied' || (row.state === 'stopped' && !row.waits)));

  /** What to do about it, or what is going on. */
  const explain = $derived.by(() => {
    if (!job || !row) return '';
    const mac = !canOpen;
    switch (stop) {
      case 'captcha':
      case 'code':
        if (mac) return 'This needs your Mac: the page is open there.';
        if (!job.pageOpen) return 'The page was closed. Try again to fill it once more.';
        return stop === 'captcha'
          ? 'Open the page, do the check, then choose Try again.'
          : 'Find the mail, open the page and enter it, then choose Try again.';
      case 'unclear':
        return 'It pressed send, but nothing on the page confirmed it. It will not send twice unless you say so.';
      case 'stuck':
        return 'Every way it tried failed. Tell it what to do, or try again.';
      case 'pick':
        return `There are several jobs at ${row.company}. Pick the ones to go on with; the others are dropped.`;
      default:
        return '';
    }
  });

  function toggle(id: string) {
    if (!job) return;
    const next = keep.includes(id) ? keep.filter((k) => k !== id) : [...keep, id];
    host.setDraft(pickKey(job.row.id), pickedDraft(next));
    host.clearProblem();
  }

  async function copy() {
    if (!job) return;
    try {
      await navigator.clipboard.writeText(job.link);
      host.notify('Link copied.');
    } catch {
      host.notify('The link could not be copied.');
    }
  }
</script>

{#if !job || !row}
  {#if read.state === 'missing'}
    <p>That job is no longer here.</p>
  {:else if read.state === 'offline'}
    <p class="sub" role="status">That is not in the saved copy.</p>
  {:else if read.state === 'failed'}
    <p class="err" role="alert">{read.reason}</p>
  {:else}
    <p class="sub" role="status">Reading</p>
  {/if}
{:else}
  <section class="standing" aria-label="Where it stands">
    <h3>{stop ? STOPS[stop] : STATES[row.state]}</h3>
    {#if saysMore(row.line)}<p>{row.line}</p>{/if}
    {#if explain}<p class="sub">{explain}</p>{/if}
    {#if row.state === 'queued' && job.review}<p class="sub">It will wait for you before it sends.</p>{/if}
  </section>

  {#if stop === 'not_eligible' && job.rule}<blockquote>{job.rule}</blockquote>{/if}
  {#if row.state === 'applied' && job.confirmation}
    <div><span class="label">The page said</span><blockquote>{job.confirmation}</blockquote></div>
  {/if}

  {#if stop === 'questions' && job.open.length}
    <QuestionList questions={job.open} {host} />
  {/if}

  {#if stop === 'pick'}
    <div>
      <div class="picks" id="apply-pick" role="group" aria-label="Jobs at {row.company}" tabindex="-1">
        {#each rivals as r (r.id)}
          <button type="button" class="chip pick" aria-pressed={keep.includes(r.id)} onclick={() => toggle(r.id)}>
            {#if keep.includes(r.id)}<Icon name="check" />{/if}
            <span>{r.title || r.site}{#if r.place}<small>{r.place}</small>{/if}</span>
          </button>
        {/each}
      </div>
      {#if invalid('apply-pick')}<div class="err" role="alert" data-problem>{invalid('apply-pick')}</div>{/if}
    </div>
  {/if}

  {#if stop === 'stuck'}
    <div>
      <label class="label" for={tellKey(row.id)}>What should it do differently?</label>
      <textarea class="field" id={tellKey(row.id)} rows="2" value={tell} use:grow={tell} aria-invalid={invalid(tellKey(row.id)) ? true : undefined} oninput={(e) => { host.setDraft(tellKey(row.id), e.currentTarget.value || undefined); host.clearProblem(); }}></textarea>
      {#if invalid(tellKey(row.id))}<div class="err" role="alert" data-problem>{invalid(tellKey(row.id))}</div>{/if}
    </div>
  {/if}

  {#if job.resume || job.resumeWhy}
    <div>
      <span class="label">Resume</span>
      {#if job.resume}<p>{job.resume}</p>{/if}
      {#if job.resumeWhy}<p class="sub">{job.resumeWhy}</p>{/if}
      {#if job.resumeFile && canOpen && sandbox}
        <p class="sub">The Sandbox opens no files.</p>
      {:else if job.resumeFile && canOpen}
        <button type="button" class="btn" disabled={host.off} onclick={() => host.run({ label: 'Open the resume', stays: true, act: () => acts.openResume(row.id) })}>Open the resume</button>
      {/if}
    </div>
  {/if}
  <Answers answers={job.answers} consents={job.consents} open={review} />
  {#if job.pages.some((p) => p.picture)}
    <Pictures id={row.id} pages={job.pages} {host} open={review} />
  {/if}
  {#if job.description}
    <details class="fold">
      <summary>The posting</summary>
      <p class="sel posting">{job.description}</p>
    </details>
  {/if}
  {#if job.steps.length}
    <details class="fold">
      <summary>What it did</summary>
      <ul class="steps">
        {#each job.steps as step, i (i)}
          <li class:bad={step.trouble}><span class="sub">{when(step.at)}</span><span>{step.text}</span></li>
        {/each}
      </ul>
    </details>
  {/if}

  <div class="actions more-actions">
    <button type="button" class="btn plain" onclick={copy}>Copy link</button>
    {#if !over && !['review', 'trouble'].includes(stop ?? '')}
      <button type="button" class="btn plain" disabled={host.off} onclick={() => host.run({ label: 'Not applying', act: () => acts.notApplying(row.id) })}>Not applying</button>
    {/if}
    <button type="button" class="btn plain" disabled={host.off} onclick={() => host.run({ label: 'Remove', act: () => acts.remove(row.id) })}>Remove</button>
  </div>
{/if}
