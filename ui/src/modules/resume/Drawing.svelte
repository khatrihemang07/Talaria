<!--
  A page as it looks: a picture, never markup, with a button over each line that can be changed.
  Pressing one opens that line under it.
-->
<script lang="ts">
  import { tick } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import type { BodyHost } from '../../lib/modules/types';
  import { useApp } from '../../shell/store.svelte';
  import LineEditor from './LineEditor.svelte';
  import Rich from './Rich.svelte';
  import type { ResumeBox, ResumeDrawing, ResumePage } from './types';
  import { pageTitle, plain } from './words';

  let { page, drawing, host }: { page: ResumePage; drawing: ResumeDrawing; host: BodyHost } = $props();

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

  const app = useApp();
  let paper = $state(0);
  let open = $state<string | null>(null);
  const line = $derived(open ? lines.get(open) : undefined);
  const box = $derived(boxes.find((b) => b.line === open));
  const percent = (part: number | null, of: number) => `${(((part ?? 0) / of) * 100).toFixed(3)}%`;
  const place = (b: ResumeBox) =>
    `left:${percent(b.x, width)};top:${percent(b.y, height)};width:${percent(b.w, width)};height:${percent(b.h, height)}`;

  let root = $state<HTMLElement>();
  async function close() {
    const from = open;
    open = null;
    await tick();
    (root?.querySelector<HTMLElement>(`[data-line="${from}"]`) ?? root)?.focus({ preventScroll: true });
  }
</script>

<div class="r-sheet" bind:this={root} tabindex="-1" style="--paper-height:{paper}px">
  <div class="r-paper" style="aspect-ratio:{width} / {height}" bind:clientHeight={paper}>
    <img {src} alt="{pageTitle(page)}, one page" draggable="false" />
    {#each boxes as b (b.line)}
      <button
        type="button"
        class="r-hit"
        class:open={open === b.line}
        style={place(b)}
        data-line={b.line}
        aria-expanded={open === b.line}
        aria-label="Edit line: {plain(lines.get(b.line)!.text)}"
        onclick={() => (open = open === b.line ? null : b.line)}
      ></button>
    {/each}
  </div>
  {#if app.mode === 'phone' && boxes.length}
    <!-- The lines on a phone's page are too small for a finger, so they are listed too. -->
    <details class="fold r-lines">
      <summary>Edit a line</summary>
      <ul class="r-spares" aria-label="Lines on the page">
        {#each boxes as b (b.line)}
          <li>
            <button type="button" onclick={() => (open = b.line)}>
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
      <div class="r-pop" style="top:calc(var(--paper-height) * {(((box.y ?? 0) + (box.h ?? 0)) / height).toFixed(4)})">
        <LineEditor {page} {line} {host} {close} />
      </div>
    {/key}
  {/if}
</div>
