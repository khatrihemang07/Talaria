<!-- Where it stands, what has happened, what the job is, and what was said for the user. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import type { BodyHost } from '../../lib/modules/types';
  import { openLink } from '../../lib/client/open-link';
  import { actionsFor } from './actions';
  import { acts, type ApplyData } from './adapter';
  import Company from './Company.svelte';
  import Posting from './Posting.svelte';
  import Standing from './Standing.svelte';
  import type { ApplyJob } from './types';
  import { notedName, when } from './words';

  let { job, host }: { job: ApplyJob; host: BodyHost } = $props();

  const row = $derived(job.row);
  const canOpen = $derived(host.onEngine);
  // The window's Done and Close have nothing to close here.
  const actions = $derived(
    actionsFor(job, host.draft, canOpen, host.screen.data<ApplyData>(), host.setDraft).actions.filter(
      (a) => !a.close && !a.page,
    ),
  );
  const over = $derived(row.stage !== 'ready' && (row.state === 'applied' || (row.state === 'stopped' && !row.waits)));
  const met = (how: string) => job.fit.filter((f) => f.how === how).length;
  const HOW = { met: ['check', 'Met'], partly: ['activity', 'Partly'], missing: ['alert', 'Missing'] } as const;

  /** The confirmation stands above, so the moment it was sent need not quote it again. */
  const sent = (text: string) =>
    job.confirmation && text === `Sent: ${row.line}` ? 'Sent, and the site confirmed it' : text;

  async function copy() {
    try {
      await navigator.clipboard.writeText(job.link);
      host.notify('Link copied.');
    } catch {
      host.notify('The link could not be copied.');
    }
  }
</script>

<div class="over">
  <div class="ov-main">
    <div class="card2">
      <Standing {job} {canOpen} {host} />
      {#if host.problem && !host.problem.field}<p class="err" role="alert">{host.problem.message}</p>{/if}
      <div class="actions">
        {#each actions as action (action.label)}
          <button type="button" class="btn {action.style ?? ''}" disabled={host.off && !!action.act} onclick={() => host.run(action)}>{action.label}</button>
        {/each}
        {#if over}<button type="button" class="btn plain" onclick={() => openLink(job.link)}>Open the posting</button>{/if}
        <button type="button" class="btn plain" onclick={copy}>Copy link</button>
        {#if !over && row.state !== 'running' && !['review', 'trouble'].includes(row.stop ?? '')}
          <button type="button" class="btn plain" disabled={host.off} onclick={() => host.run({ label: 'Not applying', act: () => acts.notApplying(row.id) })}>Not applying</button>
        {/if}
        <button type="button" class="btn plain" disabled={host.off} onclick={() => host.run({ label: 'Remove', act: () => acts.remove(row.id) })}>Remove</button>
      </div>
    </div>

    {#if job.timeline.length}
      <section class="psec" aria-label="Timeline">
        <h2>Timeline</h2>
        <ol class="timeline">
          {#each job.timeline as m, i (i)}<li><span class="when num">{when(m.at, host.screen.now.date)}</span><span>{sent(m.text)}</span></li>{/each}
        </ol>
      </section>
    {/if}
    {#if job.fit.length}
      <section class="psec" aria-label="How you fit">
        <h2>How you fit</h2>
        <p class="sub">{met('met')} met, {met('partly')} partly, {met('missing')} missing. For your information: this never stops a job.</p>
        <ul class="fit">
          {#each job.fit as f, i (i)}
            <li class={f.how}><Icon name={HOW[f.how][0]} /><span><b>{HOW[f.how][1]}:</b>{' '}{f.need}{#if f.why}<small>{f.why}</small>{/if}</span></li>
          {/each}
        </ul>
      </section>
    {/if}
    {#if job.watch.length}
      <section class="psec" aria-label="Watch out for">
        <h2>Watch out for</h2>
        {#each job.watch as w, i (i)}
          <div class="watch"><Icon name="alert" /><div><b>{notedName(w.name)}: {w.value}</b>{#if w.quote && w.quote !== w.value}<blockquote class="sel">{w.quote}</blockquote>{/if}</div></div>
        {/each}
      </section>
    {/if}
    {#if job.told.length || job.resume || job.resumeWhy}
      {@const title = row.state === 'applied' ? 'What was sent' : 'What it was told'}
      <section class="psec" aria-label={title}>
        <h2>{title}</h2>
        <dl class="dl">
          {#each job.told as g, i (i)}<dt>{g.question}</dt><dd class="sel">{g.value}</dd>{/each}
          {#if job.resume || job.resumeWhy}
            <dt>Resume</dt>
            <dd>
              {#if job.resume}<span>{job.resume}</span>{/if}
              {#if job.resumeWhy}<span class="sub">{job.resumeWhy}</span>{/if}
              {#if job.resumeFile && canOpen}
                <button type="button" class="btn" disabled={host.off} onclick={() => host.run({ label: 'Open the resume', stays: true, act: () => acts.openResume(row.id) })}>Open the resume</button>
              {/if}
            </dd>
          {/if}
        </dl>
      </section>
    {/if}
    {#if job.route.length > 1}
      <section class="psec" aria-label="Route">
        <h2>Route</h2>
        <ol class="route">
          {#each job.route as hop, i (i)}<li><span>{hop.site}</span>{#if i < job.route.length - 1}<Icon name="chevron" />{/if}</li>{/each}
        </ol>
      </section>
    {/if}
    {#if job.posting}
      <Posting posting={job.posting} />
    {:else}
      <section class="psec" aria-label="The job">
        <h2>The job</h2>
        <p class="sub">The description is read when the job runs.</p>
      </section>
    {/if}
  </div>

  <aside class="facts2" aria-label="Facts">
    <dl class="dl">
      <dt>Company</dt><dd><Company {job} {host} /></dd>
      {#each job.facts as f (f.name)}
        <dt>{notedName(f.name)}</dt>
        <dd>{f.value}{#if f.quote && f.quote !== f.value}<q class="sel">{f.quote}</q>{/if}</dd>
      {/each}
      <dt>Site</dt><dd>{row.site}</dd>
      {#if row.number}<dt>Job number</dt><dd class="sel">{row.number}</dd>{/if}
      <dt>Added</dt><dd>{when(job.addedAt, host.screen.now.date)}</dd>
      {#if job.appliedAt}<dt>Applied</dt><dd>{when(job.appliedAt, host.screen.now.date)}</dd>{/if}
    </dl>
  </aside>
</div>
