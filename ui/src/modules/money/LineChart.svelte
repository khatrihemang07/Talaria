<!--
  A line chart and the reading of it: a mouse over it, the arrow keys, Home and End, or a finger
  drawn sideways. Up and down still scrolls the page. Read out as a slider of its points.
-->
<script lang="ts">
  import { untrack } from 'svelte';
  import { useApp } from '../../shell/store.svelte';
  import { type Drawn, nearest, type Size } from './chart-line';
  import { hideTip, showTip } from '../../lib/tip';

  let {
    label,
    about,
    make,
    phone,
    touch,
    noun,
    open,
    again = undefined,
  }: {
    label: string;
    /** What is drawn: another question forgets what was being read. */
    about: string;
    make: (size: Size) => Drawn;
    phone: boolean;
    /** A finger: what opens is a button under the chart. */
    touch: boolean;
    noun: string;
    open: (key: string, byButton: boolean) => void;
    /** What was open from here, come back to: it is being read again. */
    again?: string;
  } = $props();

  const app = useApp();
  let box = $state<HTMLElement>();
  let measured = $state(0);
  const zoom = $derived(Math.max(1, app.zoom));
  const drawn = $derived(make({ width: measured || 600, zoom, phone }));
  const points = $derived(drawn.points);

  /** The point being read, none until one is. */
  let at = $state(-1);
  // Derived, so that the same question read again is no change.
  const question = $derived(about);
  let come = untrack(() => again);
  $effect(() => {
    void question;
    untrack(() => {
      at = come ? points.findIndex((p) => p.opens === come) : -1;
      come = undefined;
      hideTip();
    });
  });
  const read = $derived(at < 0 ? undefined : points[Math.min(at, points.length - 1)]);
  const now = $derived(at < 0 ? points.length - 1 : Math.min(at, points.length - 1));
  // The tip goes with the chart.
  $effect(() => hideTip);
  let pointer = 'mouse';
  let before = -1;

  function show(i: number) {
    at = Math.max(0, Math.min(points.length - 1, i));
    const point = points[at];
    if (!point || !box) return;
    const rect = box.getBoundingClientRect();
    // Inside the chart, so that it covers nothing else of the page.
    showTip(
      box,
      { title: point.title, value: point.value, rows: point.rows },
      { x: rect.left + point.x, y: rect.top + drawn.top, within: rect },
    );
  }
  function go(i = at, byButton = false) {
    const key = points[i]?.opens;
    if (!key) return;
    hideTip();
    open(key, byButton);
  }
  const under = (e: MouseEvent) =>
    nearest(
      points.map((p) => p.x),
      e.clientX - box!.getBoundingClientRect().left,
    );
  function moved(e: PointerEvent) {
    pointer = e.pointerType;
    if (points.length) show(under(e));
  }
  function keys(e: KeyboardEvent) {
    const last = points.length - 1;
    const to =
      e.key === 'ArrowRight' || e.key === 'ArrowUp'
        ? at < 0 ? 0 : at + 1
        : e.key === 'ArrowLeft' || e.key === 'ArrowDown'
          ? at < 0 ? last : at - 1
          : e.key === 'Home' ? 0 : e.key === 'End' ? last : null;
    if (to !== null) {
      e.preventDefault();
      pointer = 'key';
      show(to);
    } else if (e.key === 'Enter' && read) {
      e.preventDefault();
      go();
    } else if (e.key === 'Escape' && at >= 0) {
      e.preventDefault();
      e.stopPropagation();
      at = -1;
      hideTip();
    }
  }
</script>

<div
  class="tx-plot"
  data-at="chart"
  bind:this={box}
  bind:clientWidth={measured}
  role="slider"
  tabindex="0"
  aria-label="{label}. Arrow keys read it, Enter opens"
  aria-valuemin={0}
  aria-valuemax={Math.max(0, points.length - 1)}
  aria-valuenow={Math.max(0, now)}
  aria-valuetext={points[now]?.said ?? 'Nothing to read'}
  onpointerdown={(e) => {
    before = at;
    moved(e);
  }}
  onpointermove={moved}
  onpointerleave={(e) => e.pointerType === 'mouse' && hideTip()}
  onpointercancel={() => {
    // The finger went on to scroll the page: nothing was read.
    at = before;
    hideTip();
  }}
  onclick={(e) => pointer === 'mouse' && points.length && go(under(e))}
  onkeydown={keys}
  onblur={hideTip}
>
  <svg viewBox="0 0 {drawn.width} {drawn.height}" width={drawn.width} height={drawn.height} aria-hidden="true">
    {#each drawn.grid as g (g.y)}
      <line class={g.zero ? 'zero' : 'grid'} x1={drawn.left} x2={drawn.width} y1={g.y} y2={g.y} />
      <text class="axis" x={drawn.left - 6} y={g.y + 4} text-anchor="end">{g.label}</text>
    {/each}
    {#each drawn.areas as area, i (i)}
      <path class={area.cls ?? 'gap'} class:over={area.over} d={area.d} />
    {/each}
    {#each drawn.lines as line, i (i)}
      <path class="ln {line.cls}" d={line.d} />
    {/each}
    {#each drawn.marks as m, i (i)}
      {#if m.square}
        <rect class="mk {m.cls}" x={m.x - 3.5} y={m.y - 3.5} width="7" height="7" />
      {:else}
        <circle class="mk {m.cls}" cx={m.x} cy={m.y} r="4" />
      {/if}
    {/each}
    {#each drawn.texts as t, i (i)}
      <text class={t.cls} x={t.x} y={t.y} text-anchor={t.anchor}>{t.text}</text>
    {/each}
    {#if read}
      <line class="vguide" x1={read.x} x2={read.x} y1={drawn.top - 6} y2={drawn.base} />
      {#each read.dots as dot, i (i)}
        <circle class="ring" cx={dot.x} cy={dot.y} r="6" />
      {/each}
    {/if}
  </svg>
</div>
{#if touch}
  <div class="tx-under">
    {#if !read}
      <span class="sub">Touch the chart to read {noun}</span>
    {:else if read.button}
      <button type="button" class="btn" data-at="chart-open" onclick={() => go(at, true)}>{read.button}</button>
    {:else}
      <span class="sub">{read.title}: {read.value}</span>
    {/if}
  </div>
{/if}
{#if drawn.note}<p class="sub">{drawn.note}</p>{/if}
