<!--
  A page as it looks: a picture, never markup. With a mouse each line is a button over it. On an
  iPad a press takes the nearest line. A phone's lines are too small for a finger: pressing the
  page shows it large, and its lines are listed to be pressed.
-->
<script lang="ts">
  import { tick } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import type { BodyHost } from '../../lib/modules/types';
  import { useApp } from '../../shell/store.svelte';
  import { OPEN } from './adapter';
  import LineEditor from './LineEditor.svelte';
  import Rich from './Rich.svelte';
  import type { ResumeBox, ResumeDrawing, ResumePage } from './types';
  import { pageTitle, plain } from './words';

  let { page, drawing, host }: { page: ResumePage; drawing: ResumeDrawing; host: BodyHost } = $props();
  const app = useApp();
  const phone = $derived(app.mode === 'phone');

  const width = $derived(drawing.width || 1);
  const height = $derived(drawing.height || 1);
  const src = $derived(`data:image/svg+xml;charset=utf-8,${encodeURIComponent(drawing.svg)}`);
  const lines = $derived(new Map(page.sections.flatMap((s) => s.lines).map((l) => [l.id, l])));
  /** In reading order. None while a change waits to be decided: the page shown is not yet kept. */
  const boxes = $derived(
    page.change || page.state !== 'ready'
      ? []
      : drawing.boxes
          .filter((b) => lines.get(b.line)?.editable)
          .sort((a, b) => (a.y ?? 0) - (b.y ?? 0) || (a.x ?? 0) - (b.x ?? 0)),
  );

  const mine = $derived(`line:${page.id}:`);
  const open = $derived.by(() => {
    const at = host.draft(OPEN);
    return at?.startsWith(mine) ? at.slice(mine.length) : null;
  });
  const show = (line: string | null) => host.setDraft(OPEN, line ? mine + line : undefined);
  const line = $derived(open ? lines.get(open) : undefined);
  const box = $derived(boxes.find((b) => b.line === open));

  const percent = (part: number | null, of: number) => `${(((part ?? 0) / of) * 100).toFixed(3)}%`;
  const place = (b: ResumeBox) =>
    `left:${percent(b.x, width)};top:${percent(b.y, height)};width:${percent(b.w, width)};height:${percent(b.h, height)}`;

  let paper = $state<HTMLElement>();
  let paperHeight = $state(0);
  const large = $derived(host.draft(OPEN) === `large:${page.id}`);
  const enlarge = (on: boolean) => host.setDraft(OPEN, on ? `large:${page.id}` : undefined);

  /** A finger between lines, or just off one, means the nearest. */
  function nearest(event: MouseEvent) {
    if (app.mode !== 'tablet' || (event.target as Element).closest('.r-hit') || !paper) return;
    const at = paper.getBoundingClientRect();
    if (!at.width) return;
    const scale = width / at.width;
    const x = (event.clientX - at.left) * scale;
    const y = (event.clientY - at.top) * scale;
    const off = (b: ResumeBox) =>
      Math.hypot(
        Math.max((b.x ?? 0) - x, 0, x - (b.x ?? 0) - (b.w ?? 0)),
        Math.max((b.y ?? 0) - y, 0, y - (b.y ?? 0) - (b.h ?? 0)),
      ) / scale;
    const [first] = boxes
      .map((b) => ({ line: b.line, off: off(b) }))
      .sort((a, b) => a.off - b.off);
    if (first && first.off <= 44) show(first.line);
  }

  let root = $state<HTMLElement>();
  // However a line's editor closes, the focus goes back to its line.
  let was: string | null = null;
  /** The line beside the open one, noted while it is there: where to go if it is taken out. */
  let beside: string | undefined;
  let next: string | undefined;
  $effect(() => {
    const at = boxes.findIndex((b) => b.line === open);
    if (at >= 0) beside = (boxes[at + 1] ?? boxes[at - 1])?.line;
  });
  $effect(() => {
    const now = open;
    if (was && !now) {
      const to = next ?? was;
      next = undefined;
      void tick().then(() => {
        const found = root?.querySelector<HTMLElement>(`[data-line="${to}"]`) ?? root;
        found?.focus({ preventScroll: true });
      });
    }
    was = now;
  });
  function close(removed = false) {
    if (removed) next = beside;
    show(null);
  }
</script>

<div class="r-sheet" bind:this={root} tabindex="-1" style="--paper-height:{paperHeight}px">
  {#if phone && large}
    <button type="button" class="btn r-unzoom" aria-label="Close the large page" onclick={() => enlarge(false)}>Close</button>
  {/if}
  <div class="r-pan" data-pan={large || undefined}>
    <!-- The keyboard has the line buttons; this is a finger's way between them. -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="r-paper" class:large style="aspect-ratio:{width} / {height}" bind:this={paper} bind:clientHeight={paperHeight} onclick={nearest}>
      <img {src} alt="{pageTitle(page)}, one page" draggable="false" />
      {#if phone}
        <button type="button" class="r-zoom" aria-pressed={large} aria-label={large ? 'Show the whole page' : 'Show the page larger'} onclick={() => enlarge(!large)}></button>
        {#if box}<span class="r-hit open" style={place(box)} aria-hidden="true"></span>{/if}
      {:else}
        {#each boxes as b (b.line)}
          <button
            type="button"
            class="r-hit"
            data-opener
            class:open={open === b.line}
            style={place(b)}
            data-line={b.line}
            aria-expanded={open === b.line}
            aria-label="Edit line: {plain(lines.get(b.line)!.text)}"
            onclick={() => show(open === b.line ? null : b.line)}
          ></button>
        {/each}
      {/if}
    </div>
  </div>
  {#if phone && boxes.length}
    <details class="fold r-lines">
      <summary>Edit a line</summary>
      <ul class="r-spares" aria-label="Lines on the page">
        {#each boxes as b (b.line)}
          <li>
            <button type="button" data-opener data-line={b.line} onclick={() => show(b.line)}>
              <span><Rich text={lines.get(b.line)!.text} /><small>{lines.get(b.line)!.under}</small></span>
              <Icon name="chevron" />
            </button>
          </li>
        {/each}
      </ul>
    </details>
  {/if}
  {#if line && box}
    {#key line.id}
      <div class={phone ? 'r-below' : 'r-pop'} style={phone ? undefined : `top:calc(var(--paper-height) * ${(((box.y ?? 0) + (box.h ?? 0)) / height).toFixed(4)})`}>
        <LineEditor {page} {line} {host} {close} />
      </div>
    {/key}
  {/if}
</div>
