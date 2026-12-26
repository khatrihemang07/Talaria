<script lang="ts">
  import Icon from '../lib/design/Icon.svelte';
  import Segmented from '../lib/design/Segmented.svelte';
  import { useApp } from './store.svelte';
  import { longDate } from './dates';
  import type { Box } from './landscape';
  import Landscape from './Landscape.svelte';
  import { stacksHead } from './fit';
  import { newMenu } from './new-menu';

  let { mainWidth, mainHeight }: { mainWidth: number; mainHeight: number } = $props();
  const app = useApp();

  const ready = $derived(!app.loading && !app.error && !app.noEngine);
  const activity = $derived(app.screen === 'activity');
  const home = $derived(!activity && (app.screen === 'home' || !app.places.includes(app.screen)));
  const ui = $derived(home ? undefined : app.ui(app.screen));
  const view = $derived(
    ui &&
      app.isOn(app.screen) &&
      !app.broken[app.screen] &&
      !(app.locked(app.screen) && !app.data[app.screen]) &&
      !app.unsaved(app.screen)
      ? ui.list(app.moduleData(app.screen), app.filters[app.screen] ?? '')
      : null,
  );
  const waiting = $derived(app.home?.waiting.length ?? 0);
  const cleared = $derived(
    home && ready && !app.offline && app.home !== null && waiting === 0,
  );
  const installed = $derived(app.modules.length > 0);
  const done = $derived(
    app.handled.filter((h) => app.isOn(h.module)).map((h) => h.message).join(' '),
  );
  const title = $derived(
    app.noEngine || app.outdated
      ? 'Talaria'
      : activity
        ? 'Activity'
        : home
          ? longDate(app.now.date)
          : app.nameOf(app.screen),
  );
  const count = $derived(
    !ready ? '' : home ? (waiting ? `${waiting} waiting` : '') : (view?.count ?? ''),
  );
  const filters = $derived(ready ? view?.filters : undefined);
  const filter = $derived(app.filters[app.screen] || filters?.[0] || '');
  const options = $derived((filters ?? []).map((f) => ({ value: f, label: f })));
  const wrap = $derived(app.mode === 'phone' || (mainWidth > 0 && mainWidth < 960));
  const showFigures = $derived(
    home && ready && app.mode !== 'phone' && app.settings.figuresCollapsed && app.figureIds.length > 0,
  );

  const phone = $derived(app.mode === 'phone');
  const width = $derived(mainWidth || app.width);
  /** The least the header is; large text makes it taller. */
  const base = $derived(
    cleared
      ? Math.round((mainHeight || window.innerHeight) * 0.36)
      : home
        ? 92
        : phone && filters
          ? 104
          : 60,
  );

  let band = $state<HTMLElement>();
  /** On a phone, the count moves beside the buttons when they cannot share the title's line. */
  let stacked = $state(false);
  $effect(() => {
    void [title, count, width, app.zoom];
    const head = band?.querySelector<HTMLElement>('.head');
    const h1 = head?.querySelector('h1');
    if (!phone || !head || !h1) {
      stacked = false;
      return;
    }
    const style = getComputedStyle(head);
    const padding =
      (Number.parseFloat(style.paddingLeft) || 0) + (Number.parseFloat(style.paddingRight) || 0);
    h1.style.whiteSpace = 'nowrap';
    // Already stacked, it fills the line: measure the words, not the line.
    h1.style.flex = '0 0 auto';
    stacked = stacksHead({
      available: head.clientWidth - padding,
      title: h1.scrollWidth,
      // A module's count shares the title's line; Home's sits beneath it.
      inline: home ? 0 : (head.querySelector<HTMLElement>('.count')?.offsetWidth ?? 0),
      tools: head.querySelector<HTMLElement>('.tools')?.offsetWidth ?? 0,
    });
    h1.style.whiteSpace = '';
    h1.style.flex = '';
  });
  let grown = $state(0);
  /** What the hills are drawn to: the header as it came out. */
  const height = $derived(Math.max(base, grown));
  /** How far the words in the header reach, so the hills stay below them. */
  let words = $state(0);
  /** Where each line of words and each button is, so the sun is never behind one. */
  let covered = $state.raw<Box[]>([]);
  $effect(() => {
    void [title, count, filter, cleared, width, height, done, stacked];
    if (!band) return;
    const { left: edge, top } = band.getBoundingClientRect();
    // The words themselves, not the full-width blocks that hold them.
    const boxes = [...band.querySelectorAll('.head h1, .head .count, .doneline span, .head .filter, .head .ibtn')];
    covered = boxes.map((el) => {
      let r = el.getBoundingClientRect();
      if (el.matches('h1, span') && typeof Range.prototype.getBoundingClientRect === 'function') {
        const range = document.createRange();
        range.selectNodeContents(el);
        r = range.getBoundingClientRect();
      }
      return { left: r.left - edge, top: r.top - top, right: r.right - edge, bottom: r.bottom - top };
    });
    words = Math.max(
      0,
      ...[...band.querySelectorAll('.head h1, .head .count, .head .filter, .doneline span')].map(
        (x) => x.getBoundingClientRect().right - edge,
      ),
    );
  });

  const from = $derived(
    phone ? width * 0.35 : Math.min(width * 0.68, Math.max(words + 24, width * 0.36)),
  );
  const low = $derived(cleared ? height * 0.72 : height - (home ? 16 : 8));
  const high = $derived(
    cleared ? height * 0.26 : home ? (phone ? height * 0.5 : height * 0.3) : height * 0.34,
  );
</script>

<div class="band" class:module={!home} style="min-height:{base}px" bind:this={band} bind:clientHeight={grown} data-tauri-drag-region>
  <Landscape {width} {height} {low} {high} {from} {phone} avoid={covered} />
  <div class="gutter" data-tauri-drag-region>
  <div class="bin" data-tauri-drag-region>
    <header class="head" class:stacked data-tauri-drag-region>
      {#if activity}
        <button type="button" class="ibtn backbtn" aria-label="Back to Home" data-f="back" onclick={() => app.leaveActivity()}>
          <Icon name="back" />
        </button>
      {/if}
      <h1>{title}</h1>
      {#if count}<span class="count">{count}</span>{/if}
      {#if filters}
        {#if wrap}
          <select
            class="field filter"
            aria-label="Show"
            value={filter}
            onchange={(e) => (app.filters[app.screen] = e.currentTarget.value)}
          >
            {#each options as o (o.value)}<option value={o.value}>{o.label}</option>{/each}
          </select>
        {:else}
          <Segmented label="Show" extra="filter" {options} value={filter} onchange={(v) => (app.filters[app.screen] = v)} />
        {/if}
      {/if}
      <div class="tools">
        {#if showFigures}
          <button type="button" class="ibtn" aria-label="Show figures" title="Show figures" data-f="showfigs" disabled={app.offline} onclick={() => app.setFiguresCollapsed(false)}>
            <Icon name="panel" />
          </button>
        {/if}
        <button type="button" class="ibtn" aria-label="Search and commands" onclick={() => app.open({ kind: 'find', seed: '', target: null })}>
          <Icon name="search" />
          {#if app.keyHints}<span class="kbd">⌘K</span>{/if}
        </button>
        {#if app.newItems.length}
          <button type="button" class="ibtn new" id="newbtn" aria-haspopup="menu" aria-label="New" disabled={app.offline} title={app.offline ? app.offlineReason : undefined} onclick={(e) => newMenu(app, e.currentTarget)}>
            <Icon name="plus" /><span>New</span>
          </button>
        {/if}
      </div>
      {#if cleared && installed && app.modules.some((m) => m.status.state === 'on')}
        <p class="doneline"><b><span>All clear</span></b><span>{done || 'Nothing needs you today.'}</span></p>
      {/if}
    </header>
  </div>
</div>
</div>
