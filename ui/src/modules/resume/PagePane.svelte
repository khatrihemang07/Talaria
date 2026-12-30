<!-- Beside a telling: the general resume of one kind of role, or what it takes to make it. -->
<script lang="ts">
  import { untrack } from 'svelte';
  import Segmented from '../../lib/design/Segmented.svelte';
  import type { BodyHost } from '../../lib/modules/types';
  import { modulePane } from '../../shell/settings-index';
  import { messageOf, useApp } from '../../shell/store.svelte';
  import { acts, type PageRead, pageId, type ResumeData, readPage } from './adapter';
  import { changer } from './change.svelte';
  import Drawing from './Drawing.svelte';
  import { pageState } from './words';

  let { host }: { host: BodyHost } = $props();
  const app = useApp();
  const change = changer(app);
  const data = $derived(app.moduleData('resume') as ResumeData);
  const kinds = $derived(data.overview?.general ?? []);
  const kind = $derived(kinds.find((k) => k.id === host.draft('resume:tell:kind')) ?? kinds[0]);
  const pageOf = $derived(kind?.page?.id);

  let got = $state.raw<PageRead | null>(null);
  let failed = $state('');
  $effect(() => {
    const id = pageOf;
    // Read again whenever anything of Resume has been.
    void data;
    untrack(() => {
      if (!id) return void (got = null);
      readPage(host.module().query, id).then(
        (read) => {
          if (pageOf === id) got = read;
          failed = '';
        },
        (error) => (failed = app.offline ? 'Shown when your Mac answers.' : messageOf(error)),
      );
    });
  });
  const read = $derived(got && got.page.id === pageOf ? got : null);
  // A page takes minutes, and not every device hears when it is done.
  const making = $derived(kind?.page?.state === 'making');
  $effect(() => {
    if (!making) return;
    const timer = setInterval(() => void app.refresh(undefined, ['resume']), 3000);
    return () => clearInterval(timer);
  });
</script>

{#if kinds.length > 1}
  <Segmented label="Kind of role" extra="r-kinds" options={kinds.map((k) => ({ value: k.id, label: k.name }))} value={kind!.id} onchange={(v) => host.setDraft('resume:tell:kind', v)} />
{/if}
{#if !kind}
  <div class="r-none">
    <b>No kind of role yet</b>
    <p class="sub">A general resume is made for a kind of job you look for, such as Software Engineer.</p>
    <button type="button" class="btn" onclick={() => app.openSettings(modulePane('resume', 'kinds'))}>Add a kind of role</button>
  </div>
{:else if !kind.page}
  <div class="r-none">
    <b>No resume for {kind.name} yet</b>
    <p class="sub">{data.overview?.missing ?? 'One page, written from your highlights.'}</p>
    {#if !data.overview?.missing}
      <button type="button" class="btn primary" disabled={change.off} onclick={() => change.run(acts.make(kind.id))}>Make it</button>
    {/if}
  </div>
{:else}
  <div class="r-panehead">
    <p class="sub" role="status">{pageState(kind.page)}</p>
    <button type="button" class="btn plain" onclick={() => host.run({ label: 'Open', open: { module: 'resume', id: pageId(kind.page!.id) } })}>Open the page</button>
  </div>
  {#if failed}<p class="sub" role="status">{failed}</p>{/if}
  {#if read?.drawing}<Drawing page={read.page} drawing={read.drawing} {host} />{/if}
{/if}
{#if change.refused}<p class="err" role="alert">{change.refused}</p>{/if}
