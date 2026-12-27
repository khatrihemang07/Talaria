<!-- What was told before, oldest first: the user's words, then what came of them. -->
<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { useApp } from '../../shell/store.svelte';
  import type { BodyHost } from '../../lib/modules/types';
  import { acts, readTellings } from './adapter';
  import { changer } from './change.svelte';
  import type { ResumeTelling } from './types';
  import { when } from './words';

  let {
    tellings,
    next,
    visible,
    host,
  }: { tellings: ResumeTelling[]; next: string | null; visible: boolean; host: BodyHost } = $props();
  const app = useApp();
  const change = changer(app);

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
  /** The newest is beside the box, so that is where it starts and stays. */
  function reveal() {
    if (!log) return;
    if (app.mode !== 'phone') return void (log.scrollTop = log.scrollHeight);
    // A phone's sheet scrolls as a whole, with the box standing over its end.
    const last = [...log.querySelectorAll<HTMLElement>('.r-turn')].at(-1);
    if (!last) return;
    const box = log.parentElement?.querySelector<HTMLElement>('.r-compose');
    last.style.scrollMarginBottom = `${(box?.offsetHeight ?? 0) + 12}px`;
    last.scrollIntoView({ block: 'end' });
  }
  const newest = $derived(`${tellings.at(-1)?.id}:${tellings.at(-1)?.state}`);
  /** The user has scrolled since the newest was last brought, so it is left alone. */
  let moved = false;
  // The keyboard takes room after the sheet has opened, and would leave the oldest in sight.
  $effect(() => {
    const scroller = app.mode === 'phone' ? log?.closest('.mbody') : log;
    const resized = () => {
      if (visible && !moved) setTimeout(reveal);
    };
    const scrolled = () => (moved = true);
    window.addEventListener('resize', resized);
    window.visualViewport?.addEventListener('resize', resized);
    scroller?.addEventListener('touchmove', scrolled, { passive: true });
    scroller?.addEventListener('wheel', scrolled, { passive: true });
    return () => {
      window.removeEventListener('resize', resized);
      window.visualViewport?.removeEventListener('resize', resized);
      scroller?.removeEventListener('touchmove', scrolled);
      scroller?.removeEventListener('wheel', scrolled);
    };
  });
  $effect(() => {
    void newest;
    moved = false;
    if (visible) untrack(() => void tick().then(reveal));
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
            <span class="r-time">{when(t.at, app.now.date)}</span>
          </p>
          {#if t.state === 'failed'}
            <span class="r-acts">
            <button type="button" class="btn plain" disabled={change.off} onclick={() => change.run(acts.tellingAgain(t.id))}>Try again</button>
            <button type="button" class="btn plain" aria-label="Remove what was not taken in" disabled={change.off} onclick={() => change.run(acts.tellingUndo(t.id))}>Remove</button>
            </span>
          {:else if t.undoable && t.state === 'done'}
            <button type="button" class="btn plain" aria-label="Undo: {t.answer}" disabled={change.off} onclick={() => change.run(acts.tellingUndo(t.id))}>Undo</button>
          {/if}
        {/if}
      </div>
    </div>
  {/each}
  {#if change.refused}<p class="err" role="alert">{change.refused}</p>{/if}
</div>
