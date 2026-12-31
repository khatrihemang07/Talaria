<script lang="ts">
  import { untrack } from 'svelte';
  import Icon from '../lib/design/Icon.svelte';
  import Segmented from '../lib/design/Segmented.svelte';
  import { useApp } from './store.svelte';
  import { longDate } from './dates';
  import type { Box } from './landscape';
  import Landscape from './Landscape.svelte';
  import { newMenu } from './new-menu';
  import { screenHost } from './screen-host';

  let { mainWidth, mainHeight }: { mainWidth: number; mainHeight: number } = $props();
  const app = useApp();

  const ready = $derived(!app.loading && !app.error && !app.noEngine);
  const activity = $derived(app.screen === 'activity');
  const home = $derived(!activity && (app.screen === 'home' || !app.places.includes(app.screen)));
  const ui = $derived(home ? undefined : app.ui(app.screen));
  const page = $derived(app.page);
  const pending = $derived(app.pending(app.screen));
  // Kept while the module is read: without them the title would move when they came.
  const Tools = $derived(page || !ready || !app.isOn(app.screen) ? undefined : ui?.tools);
  const view = $derived(
    ui &&
      !pending &&
      app.isOn(app.screen) &&
      !app.broken[app.screen] &&
      !(app.locked(app.screen) && !app.data[app.screen]) &&
      !app.unsaved(app.screen)
      ? ui.list(app.moduleData(app.screen), app.filters[app.screen] ?? '', {
        onEngine: app.device.role === 'engine',
      })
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
      : page && ui?.page
        ? ui.page.title(app.moduleData(app.screen), page.id, app.reads.get(`${page.module}:${page.id}`))
      : activity
        ? 'Activity'
        : home
          ? longDate(app.now.date)
          : app.nameOf(app.screen),
  );
  const count = $derived(
    !ready || page ? '' : home ? (waiting ? `${waiting} waiting` : '') : (view?.count ?? ''),
  );
  const filters = $derived(ready && !page ? view?.filters : undefined);
  const filter = $derived(app.filters[app.screen] || filters?.[0] || '');
  const options = $derived((filters ?? []).map((f) => ({ value: f, label: f })));
  const wrap = $derived(mainWidth > 0 && mainWidth < 960);
  const showFigures = $derived(
    home && ready && app.mode !== 'phone' && app.settings.figuresCollapsed && app.figureIds.length > 0,
  );

  const phone = $derived(app.mode === 'phone');
  const width = $derived(mainWidth || app.width);
  // A phone on its side keeps its header one low line, under the bar rather than below it.
  const low1 = $derived(app.sideways);
  /** The least the header is; large text makes it taller. */
  let barHeight = $state(0);
  const base = $derived.by(() => {
    if (low1) return 0;
    const tall = cleared ? Math.round((mainHeight || window.innerHeight) * 0.36) : 0;
    // The phone's bar lies over the top of the header, and its words set the rest.
    if (phone) return Math.max(0, tall - (barHeight || 56));
    return tall || (home ? 92 : 60);
  });

  let band = $state<HTMLElement>();
  let bar = $state<HTMLElement>();
  let under = $state(false);
  let titleGone = $state(false);
  function scrolled() {
    const scroller = bar?.parentElement;
    const h1 = band?.querySelector('h1');
    if (!bar || !scroller || !h1) return;
    under = scroller.scrollTop > 0;
    // Where the title shares the bar's line it has to be mostly gone before the bar says it.
    const edge = bar.getBoundingClientRect();
    const gone = low1 ? edge.top + edge.height / 3 : edge.bottom;
    titleGone = under && h1.getBoundingClientRect().bottom <= gone;
  }
  $effect(() => {
    void title;
    const scroller = bar?.parentElement;
    if (!scroller) return;
    scroller.addEventListener('scroll', scrolled, { passive: true });
    untrack(scrolled);
    return () => scroller.removeEventListener('scroll', scrolled);
  });

  let chips = $state<HTMLElement>();
  $effect(() => {
    void filter;
    const chosen = chips?.querySelector('[aria-checked="true"]');
    if (!chips || !chosen) return;
    // Sideways only: scrollIntoView would move the page too.
    const row = chips.getBoundingClientRect();
    const chip = chosen.getBoundingClientRect();
    if (chip.left < row.left + 16) chips.scrollLeft += chip.left - row.left - 16;
    else if (chip.right > row.right - 16) chips.scrollLeft += chip.right - row.right + 16;
  });
  let grown = $state(0);
  /** What the hills are drawn to: the header as it came out. */
  const height = $derived(Math.max(base, grown));
  /** How far the words in the header reach, so the hills stay below them. */
  let words = $state(0);
  /** Where each line of words and each button is, so the sun is never behind one. */
  let covered = $state.raw<Box[]>([]);
  $effect(() => {
    void [title, count, filter, cleared, width, height, done, barHeight];
    if (!band) return;
    const { left: edge, top } = band.getBoundingClientRect();
    // The words themselves, not the full-width blocks that hold them.
    const boxes = [...band.querySelectorAll('.head h1, .head .count, .doneline span, .head .filter, .head .ibtn')];
    const search = bar?.querySelector('.ibtn');
    if (search) boxes.push(search);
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

{#snippet backButton()}
  <button type="button" class="ibtn backbtn" aria-label="Back to Home" data-f="back" onclick={() => app.leaveActivity()}>
    <Icon name="back" />
  </button>
{/snippet}

{#snippet pageBack()}
  <button type="button" class="ibtn backbtn ofpage" aria-label="Back to {app.nameOf(app.screen)}" data-f="back" onclick={() => app.leavePage()}>
    <Icon name="back" />
  </button>
{/snippet}

{#snippet searchButton()}
  <button type="button" class="ibtn" id="searchbtn" aria-label="Search and commands" onclick={() => app.open({ kind: 'find', seed: '', target: null })}>
    <Icon name="search" />
    {#if app.keyHints}<span class="kbd">⌘K</span>{/if}
  </button>
{/snippet}

{#if phone}
  <div class="topbar" class:under class:on={titleGone} style:margin-bottom={barHeight ? `-${barHeight}px` : null} bind:this={bar} bind:offsetHeight={barHeight}>
    <!-- On the phone Back stays in the bar, where scrolling cannot take it away. -->
    {#if activity}{@render backButton()}{:else if page}{@render pageBack()}{/if}
    <!-- The h1 below says this to a screen reader. -->
    <b aria-hidden="true">{home && !app.noEngine && !app.outdated ? 'Today' : title}</b>
    {@render searchButton()}
  </div>
{/if}

<div class="band" class:module={!home} style="min-height:{base}px" style:padding-top={phone && !low1 && barHeight ? `${barHeight}px` : null} bind:this={band} bind:clientHeight={grown} data-tauri-drag-region="deep">
  <Landscape {width} {height} {low} {high} {from} {phone} avoid={covered} />
  <div class="gutter">
  <div class="bin">
    <header class="head" class:tooled={!!Tools}>
      {#if activity && !phone}
        {@render backButton()}
      {:else if page && !phone}
        {@render pageBack()}
      {/if}
      <h1>{title}</h1>
      {#if count}<span class="count">{count}</span>{/if}
      {#if filters && !phone}
        {#if wrap}
          <select
            class="field filter"
            aria-label="Show"
            value={filter}
            onchange={(e) => app.setFilter(app.screen, e.currentTarget.value)}
          >
            {#each options as o (o.value)}<option value={o.value}>{o.label}</option>{/each}
          </select>
        {:else}
          <Segmented label="Show" extra="filter" {options} value={filter} onchange={(v) => app.setFilter(app.screen, v)} />
        {/if}
      {/if}
      {#if phone && Tools}
        <div class="tools"><Tools host={screenHost(app, app.screen)} /></div>
      {/if}
      {#if !phone}
        <div class="tools">
          {#if Tools}<Tools host={screenHost(app, app.screen)} />{/if}
          {#if showFigures}
            <button type="button" class="ibtn" aria-label="Show figures" title="Show figures" data-f="showfigs" disabled={app.offline} onclick={() => app.setFiguresCollapsed(false)}>
              <Icon name="panel" />
            </button>
          {/if}
          {@render searchButton()}
          {#if app.newItems.length && !ui?.tools}
            <button type="button" class="ibtn new" id="newbtn" aria-haspopup="menu" aria-label="New" disabled={app.offline} title={app.offline ? app.offlineReason : undefined} onclick={(e) => newMenu(app, e.currentTarget)}>
              <Icon name="plus" /><span>New</span>
            </button>
          {/if}
        </div>
      {/if}
      {#if cleared && installed && app.modules.some((m) => m.status.state === 'on')}
        <p class="doneline"><b><span>All clear</span></b><span>{done || 'Nothing needs you today.'}</span></p>
      {/if}
    </header>
  </div>
</div>
</div>

{#if phone && filters}
  <div class="chiprow" bind:this={chips}>
    <Segmented label="Show" {options} value={filter} onchange={(v) => app.setFilter(app.screen, v)} />
  </div>
{/if}
