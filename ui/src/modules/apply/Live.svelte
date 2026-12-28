<!-- Watching the running job: a large picture, the agent's own sentence, then what it does. -->
<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import Segmented from '../../lib/design/Segmented.svelte';
  import type { PanelHost } from '../../lib/modules/types';
  import { queries } from './adapter';
  import Doing from './Doing.svelte';
  import { stopJob } from './live';
  import ResumeScreen from './ResumeScreen.svelte';
  import { RESUME_TITLE, readingStart } from './resumePicture';
  import Zoom from './Zoom.svelte';
  import type { ApplyLive } from './types';
  import { busyLine, clock, jobName, markOf, moneySoFar, underTitle } from './words';

  let { host }: { host: PanelHost } = $props();

  /** A separate, small question, so that each action does not read the whole list again. */
  const EVERY = 1000;
  let live = $state.raw<ApplyLive | null>(null);
  let failed = $state(false);
  let picture = $state<string | null>(null);
  /** The number of the picture held; asked again only when it changes. */
  let shown = 0;
  /** The jobs seen running while open, so that how each ended is said. */
  let watched = $state<string[]>([]);
  let asking = false;

  const query = (name: string, input: unknown) => host.query(name, input);
  async function ask() {
    if (asking) return;
    asking = true;
    try {
      const got = await queries.live(query);
      failed = false;
      const id = got.job?.id;
      if (id && id !== live?.job?.id) {
        following = true;
        picture = null;
        shown = 0;
        chosen = null;
        large = null;
        returned = false;
      }
      if (id && !watched.includes(id)) watched = [...watched, id];
      live = got;
      if (got.picture && got.picture !== shown) {
        const next = await queries.livePicture(query);
        // The job may have changed while it was read.
        if (live?.job?.id === id) {
          picture = next.data;
          shown = next.picture;
        }
      }
    } catch {
      failed = true;
    }
    asking = false;
  }
  onMount(() => {
    untrack(() => void ask());
    const timer = setInterval(() => void ask(), EVERY);
    return () => clearInterval(timer);
  });

  const job = $derived(live?.job ?? null);
  const SHOWN = [
    { value: 'page', label: 'Page' },
    { value: 'resume', label: 'Resume' },
  ];
  /** What the user chose to see; until then the resume is shown while there is no page. */
  let chosen = $state<string | null>(null);
  const paper = $derived(!!live?.resumeDrawing && (chosen ? chosen === 'resume' : !picture));
  /** The resume, large in place of the rest: a second dialog would close this one. */
  let large = $state<string | null>(null);
  let returned = $state(false);
  function enlarge(src: string) {
    chosen = 'resume';
    large = src;
  }
  function shrink() {
    large = null;
    returned = true;
  }
  $effect(() => {
    host.backStep(
      large
        ? () => {
            shrink();
            return true;
          }
        : null,
    );
  });
  const ended = $derived(
    live?.ended && live.ended.id !== job?.id && watched.includes(live.ended.id) ? live.ended : null,
  );
  function openEnded(id: string) {
    host.close();
    host.open(id);
  }
  function resume() {
    void host.act('resume', null).then(ask);
  }

  let steps = $state<HTMLElement>();
  /** Until the user scrolls up to read something older. */
  let following = true;
  /** The size of the list as it was last seen: turning the phone moves it, and not the user. */
  let size = '';
  function resized() {
    const now = steps ? `${steps.clientWidth} ${steps.clientHeight}` : '';
    if (now === size) return false;
    size = now;
    if (steps && following) steps.scrollTop = steps.scrollHeight;
    return true;
  }
  function scrolled() {
    if (!steps || resized()) return;
    following = steps.scrollHeight - steps.scrollTop - steps.clientHeight < 8;
  }
  $effect(() => {
    void live?.doing.length;
    if (steps && following) steps.scrollTop = steps.scrollHeight;
  });
  $effect(() => {
    if (!steps || typeof ResizeObserver === 'undefined') return;
    const watch = new ResizeObserver(() => void resized());
    watch.observe(steps);
    return () => watch.disconnect();
  });
</script>

<!-- Before the app's own keys, which would close the whole live view. -->
<svelte:window onkeydowncapture={(e) => {
  if (!large || e.key !== 'Escape') return;
  e.preventDefault();
  shrink();
}} />

{#if large}
  <Zoom src={large} title={RESUME_TITLE} {host} made start={readingStart(host.phone)} back={shrink} />
{:else}
<header class="mh">
  <b>Live view</b><span class="pos"></span>
  <button type="button" class="ibtn" aria-label="Close" data-first onclick={() => host.close()}><Icon name="close" /></button>
</header>
<div class="mbody">
  <div class="mc">
    {#if ended}
      <div class="ended" role="status">
        <div class="grow"><b>{jobName(ended)}: {markOf(ended).label.toLowerCase()}.</b><p>{ended.line}</p></div>
        <button type="button" class="btn" onclick={() => openEnded(ended.id)}>Open the job</button>
      </div>
    {/if}
    {#if host.off}
      <p class="sub" role="status">Your Mac is not answering, so nothing can be watched.</p>
    {:else if failed && !live}
      <p class="sub" role="status">That could not be read.</p>
    {:else if !live}
      <p class="sub" role="status">Reading</p>
    {:else if !job}
      <div class="idle">
        {#if live.paused}
          <h2>The queue is paused</h2>
          <p>{live.queued ? `${live.queued === 1 ? '1 job is' : `${live.queued} jobs are`} waiting. Nothing starts until you resume.` : 'Nothing is waiting.'}</p>
          <button type="button" class="btn primary" disabled={host.off} onclick={resume}>Resume queue</button>
        {:else}
          <h2>{live.queued ? 'The next job starts in a moment' : 'Nothing is running'}</h2>
          {#if !live.queued}<p>Start a job to watch it here.</p>{/if}
        {/if}
      </div>
    {:else}
      <div class="watching">
        <div class="wleft">
          <div class="whose">
            <div>
              <h2>{job.title || job.site}</h2>
              <p class="sub">{[underTitle(job), live.queued ? `${live.queued} queued after it` : ''].filter(Boolean).join(' · ')}</p>
            </div>
            <!-- Beside the name, so that it takes no height from Time and Stop. -->
            {#if live.resumeDrawing && live.picture}
              <Segmented label="Screen" options={SHOWN} value={paper ? 'resume' : 'page'} onchange={(v) => (chosen = v)} />
            {/if}
          </div>
          {#if paper}
            {#key job.id}<ResumeScreen id={job.id} {query} {enlarge} focus={returned} />{/key}
          {:else}
            <div class="screen">
              {#if picture}
                <img src="data:image/webp;base64,{picture}" alt="The page now{live.page ? `: ${live.page.title || live.page.site}` : ''}" />
              {:else}
                <p class="sub" role="status">{live.busy?.what === 'resume' ? 'Making the resume' : 'Opening the page'}</p>
              {/if}
            </div>
          {/if}
          <div class="meters">
            <span><small>Time</small><b class="num">{clock(live.seconds)}</b></span>
            <span><small>AI cost</small><b class="num">{#if live.usd === null}Not known yet{:else}{moneySoFar(live.usd)}{/if}</b></span>
            <span><small>Page</small><b>{live.page ? live.page.number : 'Posting'}</b></span>
            <span class="grow"></span>
            <button type="button" class="btn" disabled={host.off} onclick={() => stopJob(host, job.id, live!.clicked)}>{live.clicked ? 'Stop, it may be sent' : 'Stop'}</button>
          </div>
          <p class="sub">{live.clicked ? 'The last button has been pressed. Stopping now does not take it back.' : 'Stop ends this attempt and keeps the job.'}{live.paused ? ' The queue pauses after this job.' : ''}</p>
        </div>
        <div class="wright">
          {#if live.words}<p class="agentsaid" role="status">{live.words}</p>{/if}
          <div class="livesteps" bind:this={steps} onscroll={scrolled}>
            {#if live.doing.length}<Doing doing={live.doing} live />{:else}<p class="sub">What it does appears here.</p>{/if}
            <!-- Always here, so that a wait moves nothing; outside the list, which is read out. -->
            <p class="busy sub num">{busyLine(live.busy)}</p>
          </div>
        </div>
      </div>
    {/if}
  </div>
</div>
{/if}
