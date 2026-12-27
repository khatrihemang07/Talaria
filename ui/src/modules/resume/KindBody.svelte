<!-- A kind of role whose general resume has not been made. Once it is being made, its page opens. -->
<script lang="ts">
  import { untrack } from 'svelte';
  import type { BodyHost } from '../../lib/modules/types';
  import { useApp } from '../../shell/store.svelte';
  import { pageId } from './adapter';
  import type { ResumeKind } from './types';

  let { kind, missing, empty }: { kind: ResumeKind; missing: string | null; empty: boolean; host: BodyHost } =
    $props();
  const app = useApp();

  $effect(() => {
    const page = kind.page?.id;
    if (!page) return;
    untrack(() => app.modal.open({ module: 'resume', id: pageId(page) }));
  });
</script>

{#if kind.about}<p>{kind.about}</p>{/if}
{#if missing}
  <p class="r-suggested" role="status">{missing}</p>
{:else if empty}
  <p class="sub">There is nothing to write it from yet. Tell it about your work first.</p>
{:else}
  <p class="sub">One page for this kind of job, written from your highlights. It takes a few minutes, and you can close this meanwhile.</p>
{/if}
