<script lang="ts">
  import { tick } from 'svelte';
  import { modulePane } from './settings-index';
  import ItemRow from '../home/ItemRow.svelte';
  import type { ListAction } from '../lib/modules/types';
  import { screenHost } from './screen-host';
  import Skeleton from './Skeleton.svelte';
  import { SKELETON_AFTER, useApp } from './store.svelte';

  let { id }: { id: string } = $props();
  const app = useApp();

  const info = $derived(app.info(id));
  const failed = $derived(
    info?.status.state === 'failed' ? info.status.reason : (app.broken[id] ?? null),
  );
  const ui = $derived(app.ui(id));
  const retrying = $derived(app.retrying.includes(id));
  const locked = $derived(app.locked(id));
  const pending = $derived(app.pending(id));
  /** Said only of a wait long enough to be noticed. */
  let late = $state(false);
  $effect(() => {
    if (!pending) return;
    const timer = setTimeout(() => {
      late = true;
    }, SKELETON_AFTER);
    return () => {
      clearTimeout(timer);
      late = false;
    };
  });
  const view = $derived(
    ui && !failed && !pending
      ? ui.list(app.moduleData(id), app.filters[id] ?? '', { onEngine: app.device.role === 'engine', today: app.now.date })
      : null,
  );
  /** Just under the notice: where this stands is where the page is being read from. */
  let mark = $state<HTMLElement>();
  let said: string | undefined;
  let had = false;
  // A notice that comes or goes on a phone leaves what is below it where it was.
  $effect.pre(() => {
    const text = view?.notice?.text;
    const loaded = id in app.data;
    const changed = text !== said && had && app.mode === 'phone';
    said = text;
    had = loaded;
    const scroller = changed ? document.getElementById('scroll') : null;
    if (!scroller || !mark) return;
    const before = mark.getBoundingClientRect().top;
    void tick().then(() => {
      if (mark?.isConnected) scroller.scrollTop += mark.getBoundingClientRect().top - before;
    });
  });

  function run(action: ListAction) {
    const { act } = action;
    if (action.filter !== undefined) app.setFilter(id, action.filter);
    else if (action.settings) {
      app.openSettings(modulePane(id, action.settings === true ? undefined : action.settings));
    }
    else if (action.open) app.modal.open({ module: id, id: action.open });
    else if (act)
      void app.attempt(async () => {
        await app.quietly(id, act.name, act.input);
        await app.refresh();
      });
  }
</script>

{#if locked && !pending}
  <div class="banner" role="status">
    <span class="grow"><b>{app.updateLine(app.nameOf(id))}</b> {app.data[id] ? 'This is what was here before the update; changes are off.' : `${app.nameOf(id)} keeps working on your Mac, and everything else works here.`}</span>
  </div>
{/if}
{#snippet rows()}
  {#if late}<Skeleton />{/if}
{/snippet}

{#if pending}
  {#if ui?.waiting}
    {@const Waiting = ui.waiting}
    <Waiting host={screenHost(app, id)} children={rows} />
  {:else}
    {@render rows()}
  {/if}
{:else if locked && !(ui && app.data[id])}
  <!-- Nothing saved to show beneath the message. -->
{:else if app.unsaved(id)}
  <div class="empty">
    <h2>Nothing saved for {app.nameOf(id)}</h2>
    <p>It can be read when your Mac answers.</p>
  </div>
{:else if failed}
  <div class="empty" role="alert">
    <h2>{app.nameOf(id)} is not working</h2>
    <p>{failed}</p>
    <div class="actions">
      <button type="button" class="btn primary" disabled={retrying || app.offline} onclick={() => app.retryModule(id)}>
        {#if retrying}<span class="spin" aria-hidden="true"></span>Retrying{:else}Retry{/if}
      </button>
      <button type="button" class="btn" onclick={() => app.openSettings(modulePane(id))}>Open its settings</button>
    </div>
  </div>
{:else if view}
  {@const Own = ui?.screen}
  {#if view.summary}
    {@const Summary = view.summary.component}
    <div class="budgetslot"><Summary {...view.summary.props} /></div>
  {/if}
  {#if view.notice}
    {@const action = view.notice.action}
    <div class="banner" role={view.notice.alert ? 'alert' : 'status'}>
      <span class="grow">{view.notice.text}</span>
      {#if action}<button type="button" class="btn" disabled={!action.settings && (app.offline || locked)} onclick={() => run(action)}>{action.label}</button>{/if}
    </div>
  {/if}
  <div bind:this={mark}></div>
  {#if Own}
    <Own host={screenHost(app, id)} />
  {:else}
  {#each view.sections as section (section.label)}
    <section aria-label={section.label}>
      {#if section.heading}<div class="sh"><h2>{section.heading}</h2></div>{/if}
      {#if section.rows.length}
        <div class="list">
          {#each section.rows as row (row.id)}
            <ItemRow {row} item={{ module: id, id: row.id }} list="all" />
          {/each}
        </div>
      {/if}
    </section>
  {/each}
  {#if view.loading}
    <p class="quiet" role="status">{app.away ? 'That is not in the saved copy.' : view.loading}</p>
  {:else if view.sections.every((s) => !s.rows.length)}
    <div class="empty">
      <h2>{view.empty.title}</h2>
      <p>{view.empty.text}</p>
      {#if view.empty.action}
        {@const action = view.empty.action}
        <button type="button" class="btn" class:primary={action.style === 'primary'} onclick={() => run(action)}>{action.label}</button>
      {/if}
    </div>
  {/if}
  {#if view.more && !view.loading}
    <div class="more"><button type="button" class="btn" disabled={app.offline} onclick={() => app.showMore(id)}>Show more</button></div>
  {/if}
  {/if}
{:else}
  <div class="empty">
    <h2>{app.nameOf(id)}</h2>
    <p>This version of Talaria has no screen for this module.</p>
  </div>
{/if}
