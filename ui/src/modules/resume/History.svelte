<!-- What was told before, oldest first: the user's words, then what came of them. -->
<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { useApp } from '../../shell/store.svelte';
  import type { BodyHost } from '../../lib/modules/types';
  import { acts, readTellings } from './adapter';
  import { changer } from './change.svelte';
  import type { ResumeTelling } from './types';
  import { when } from './words';

  let { tellings, next, host }: { tellings: ResumeTelling[]; next: string | null; host: BodyHost } =
    $props();
  const change = changer(useApp());

  let older = $state<ResumeTelling[]>([]);
  let cursor = $state<string | null | undefined>(undefined);
  const before = $derived(cursor === undefined ? next : cursor);
  const shown = $derived([
    ...older.filter((o) => !tellings.some((t) => t.id === o.id)),
    ...tellings,
  ]);

  async function earlier() {
    if (!before) return;
    const page = await readTellings(host.module().query, before);
    older = [...page.tellings, ...older];
    cursor = page.next;
  }

  let log = $state<HTMLElement>();
  // The newest is beside the box, so that is where it starts and stays.
  const newest = $derived(`${tellings.at(-1)?.id}:${tellings.at(-1)?.state}`);
  $effect(() => {
    void newest;
    untrack(() => void tick().then(() => log && (log.scrollTop = log.scrollHeight)));
  });
</script>

<div class="r-log" role="log" aria-label="What you have told it" bind:this={log}>
  {#if before}
    <button type="button" class="btn plain r-earlier" disabled={host.off} onclick={earlier}>Show earlier</button>
  {/if}
  {#each shown as t (t.id)}
    <div class="r-turn">
      <div class="r-said">
        <p class="sel">{t.text}</p>
        {#if t.with}<p class="sub">With {t.with}</p>{/if}
      </div>
      <div class="r-came">
        {#if t.state === 'working'}
          <p class="sub" role="status"><span class="spin" aria-hidden="true"></span> Reading what you told it</p>
        {:else}
          <p class={t.state === 'failed' ? 'err' : 'sub'}>
            {t.state === 'undone' ? 'Taken back.' : t.answer}
            <span class="r-time">{when(t.at)}</span>
          </p>
          {#if t.state === 'failed'}
            <button type="button" class="btn plain" disabled={change.off} onclick={() => change.run(acts.tellingAgain(t.id))}>Try again</button>
          {:else if t.undoable && t.state === 'done'}
            <button type="button" class="btn plain" aria-label="Undo: {t.answer}" disabled={change.off} onclick={() => change.run(acts.tellingUndo(t.id))}>Undo</button>
          {/if}
        {/if}
      </div>
    </div>
  {/each}
  {#if change.refused}<p class="err" role="alert">{change.refused}</p>{/if}
</div>
