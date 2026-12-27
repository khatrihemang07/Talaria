<!--
  Telling: the box and what was told on one side, what was understood on the other. On a phone
  they are tabs, all kept, so that nothing typed is lost between them.
-->
<script lang="ts">
  import { onDestroy, untrack } from 'svelte';
  import Segmented from '../../lib/design/Segmented.svelte';
  import type { BodyHost, ItemRead } from '../../lib/modules/types';
  import { useApp } from '../../shell/store.svelte';
  import { aboutOf, OPEN, type ResumeData, type TellRead } from './adapter';
  import Highlights from './Highlights.svelte';
  import History from './History.svelte';
  import PagePane from './PagePane.svelte';
  import { markSeenOnLeaving } from './seen';
  import State from './State.svelte';
  import TellBox from './TellBox.svelte';
  import { isFresh } from './words';

  let { id, read, host }: { id: string; read: ItemRead<TellRead>; host: BodyHost } = $props();
  const app = useApp();
  const data = $derived(app.moduleData('resume') as ResumeData);
  const phone = $derived(app.mode === 'phone');
  const got = $derived(read.value);
  const entries = $derived(got?.entries ?? []);
  const about = $derived(aboutOf(id));
  const gap = $derived(data.overview?.adding.find((g) => g.id === about.gap));
  const highlight = $derived(entries.flatMap((e) => e.highlights).find((h) => h.id === about.highlight));
  const entry = $derived(entries.find((e) => e.id === (about.entry ?? highlight?.entry)));
  const asked = $derived(gap?.question ?? highlight?.question ?? '');
  const working = $derived(!!got?.tellings.some((t) => t.state === 'working'));
  const keys = $derived({ text: `resume:tell:text:${id}`, repo: `resume:tell:repo:${id}`, file: `resume:tell:file:${id}` });

  const tab = $derived(host.draft('resume:tell:tab') ?? 'tell');
  const side = $derived(host.draft('resume:tell:side') ?? 'highlights');
  const view = $derived(phone ? tab : side);
  const TABS = [
    { value: 'highlights', label: 'Highlights' },
    { value: 'page', label: 'Page' },
  ];

  // Opened again, it is to tell something, whatever was being looked at.
  onDestroy(() => {
    host.setDraft('resume:tell:tab', undefined);
    host.setDraft(OPEN, undefined);
  });

  let root = $state<HTMLElement>();
  const saw = markSeenOnLeaving(untrack(() => host), () => root);
  $effect(() => {
    if (phone && tab !== 'highlights') return;
    if (!phone && side !== 'highlights') return;
    saw(entries.flatMap((e) => e.highlights).filter(isFresh).map((h) => h.id));
  });
</script>

<div class="r-telling" class:phone bind:this={root}>
  {#if phone}
    <Segmented label="Tell, highlights or page" extra="r-tabs" options={[{ value: 'tell', label: 'Tell' }, ...TABS]} value={tab} onchange={(v) => host.setDraft('resume:tell:tab', v === 'tell' ? undefined : v)} />
  {/if}
  <div class="r-left" hidden={phone && tab !== 'tell'}>
    {#if got?.tellings.length}
      <History tellings={got.tellings} next={got.next} visible={!phone || tab === 'tell'} {host} />
    {:else if got}
      <div class="r-log r-hello">
        <b>Say it the way you would to a friend</b>
        <p class="sub">A job, a project or one thing you fixed. What it was like before, what you did, what changed. Numbers help, and anything missing is asked for.</p>
      </div>
    {:else}
      <div class="r-log"><State {read} gone="That is no longer here." /></div>
    {/if}
    <div class="r-compose">
      {#if asked}<p class="r-asked">{asked}</p>{:else if entry}<p class="r-asked">About {entry.name}</p>{/if}
      <TellBox {keys} {host} prompt={asked ? 'Your answer' : 'What did you work on?'} />
    </div>
  </div>
  <div class="r-right" hidden={phone && tab === 'tell'}>
    {#if !phone}
      <Segmented label="Highlights or page" options={TABS} value={side} onchange={(v) => host.setDraft('resume:tell:side', v)} />
    {/if}
    <div class="r-scroll">
      {#if view === 'page'}
        <PagePane {host} />
      {:else if got}
        <Highlights {entries} first={entry?.id} {working} {host} />
      {:else}
        <State {read} gone="That is no longer here." />
      {/if}
    </div>
  </div>
</div>
