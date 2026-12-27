<!-- Where a job stands, in plain words, with whatever its stop needs filled in. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import type { BodyHost } from '../../lib/modules/types';
  import QuestionList from './QuestionList.svelte';
  import ReadyOptions from './ReadyOptions.svelte';
  import { stopJob } from './live';
  import { picked, pickedDraft, pickKey } from './stops';
  import type { ApplyJob } from './types';
  import { HEARD, markOf, repeats, STATES, STOPS } from './words';

  let { job, canOpen, host }: { job: ApplyJob; canOpen: boolean; host: BodyHost } = $props();

  const row = $derived(job.row);
  const stop = $derived(row.stop);
  const rivals = $derived([row, ...job.rivals]);
  const keep = $derived(picked(host.draft(pickKey(row.id))));
  const problem = $derived(host.problem?.field === 'apply-pick' ? host.problem.message : '');

  /** The questions stand right below, so the box counts them and does not repeat one. */
  const asks = $derived(!row.again && stop === 'questions' ? job.open.length : 0);
  const heading = $derived(
    asks
      ? `It needs ${asks === 1 ? '1 answer' : `${asks} answers`}`
      : row.again
        ? 'You stopped it'
        : stop
          ? job.same
            ? 'You have this posting here already'
            : STOPS[stop].title
          : row.state === 'running' && host.off
            ? 'Was applying when last seen'
            : row.heard
              ? HEARD[row.heard].label
              : STATES[row.state],
  );
  /** What the site said when the application reached it; what its mails say comes after. */
  const said = $derived(row.state === 'applied' && !row.heard ? job.confirmation : null);
  /** What waits says so only while it does. */
  const means = $derived(
    !row.heard || ((row.heard === 'asks' || row.heard === 'offer') && !job.asking)
      ? ''
      : HEARD[row.heard].means,
  );
  /** A silence, or a mail that may be about it, is news the confirmation does not hold. */
  const news = $derived((row.quiet || row.probable) && !(said && repeats(said, row.line)));
  /** What to do about it, or what is going on. */
  const explain = $derived.by(() => {
    if (row.again) return 'The job and what was filled are kept.';
    switch (stop) {
      case 'captcha':
      case 'code':
        if (!canOpen) return 'This needs your Mac: the page is open there.';
        if (!job.pageOpen) return 'The page was closed. Try again to fill it once more.';
        return stop === 'captcha'
          ? 'Open the page, do the check, then choose Try again.'
          : 'Find the mail, open the page and enter it, then choose Try again.';
      case 'unclear':
        return 'It pressed send, but nothing on the page confirmed it. It will not send twice unless you say so.';
      case 'stuck':
        return 'Every way it tried failed. Say what to do in a message, or try again.';
      case 'pick':
        return `There are several jobs at ${row.company}. Pick the ones to go on with; the others are dropped.`;
      default:
        return row.state === 'ready' ? 'Nothing is opened until you start it.' : '';
    }
  });

  function toggle(id: string) {
    const next = keep.includes(id) ? keep.filter((k) => k !== id) : [...keep, id];
    host.setDraft(pickKey(row.id), pickedDraft(next));
    host.clearProblem();
  }
</script>

<section class="standing" aria-label="Where it stands" class:bad={markOf(row).tone === 'bad'}>
  <h3>{heading}</h3>
  {#if asks}
    <p class="sub">Nothing has been sent.</p>
  {:else if said}
    <!-- The row's line is this same sentence, so it is said only here. -->
    {#if news}<p>{row.line}</p>{/if}
    <blockquote class="sel">{said}</blockquote>
    {#if job.reference && !said.includes(job.reference)}<p class="sub">Reference <span class="sel">{job.reference}</span></p>{/if}
  {:else if row.line && row.line !== markOf(row).label}
    <p>{row.line}</p>
  {/if}
  {#if means}<p class="sub">{means}</p>{/if}
  {#if explain}<p class="sub">{explain}</p>{/if}
  {#if row.state === 'queued' && job.review}<p class="sub">It will wait for you before it sends.</p>{/if}
  {#if row.state === 'running'}
    <button type="button" class="btn" disabled={host.off} onclick={() => stopJob(host.screen, row.id)}>Stop</button>
  {/if}
</section>

{#if stop === 'not_eligible' && job.rule && !repeats(job.rule, row.line)}<blockquote>{job.rule}</blockquote>{/if}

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
    {#if problem}<div class="err" role="alert" data-problem>{problem}</div>{/if}
  </div>
{/if}

{#if row.state === 'ready' || row.state === 'queued'}
  <ReadyOptions {row} host={host.screen} />
{/if}
