<script lang="ts">
  import type { ItemRef, WaitingItem } from '../lib/client/bindings';
  import { useApp } from '../shell/store.svelte';
  import { shortDate } from '../shell/dates';
  import { actionsBelow } from '../shell/fit';
  import { keyOf } from '../shell/modal-controller.svelte';
  import Figures from './Figures.svelte';
  import ItemRow from './ItemRow.svelte';
  import MiniFigures from './MiniFigures.svelte';

  const app = useApp();
  const home = $derived(app.home);
  const installed = $derived(app.modules.length > 0);
  const anyOn = $derived(app.modules.some((m) => m.status.state !== 'off'));
  const waiting = $derived(home?.waiting ?? []);
  const clear = $derived(waiting.length === 0);
  const locked = $derived(app.modules.filter((m) => app.isOn(m.id) && app.locked(m.id)));
  const failed = $derived(app.modules.filter((m) => m.status.state === 'failed'));
  const figures = $derived(!app.settings.figuresCollapsed && app.figureIds.length > 0);

  const tileFor = (module: string) => {
    const ui = app.ui(module);
    return { icon: ui?.icon ?? ('gear' as const), tint: ui?.tint ?? ('grey' as const) };
  };
  const open = (item: ItemRef) => app.modal.open(item);

  function rowAction(w: WaitingItem, first: boolean) {
    const short = app.mode === 'phone' ? app.ui(w.item.module)?.shortAction?.(w.action) : undefined;
    return {
      text: short ?? w.action,
      label: `${w.action}: ${w.subtitle}`,
      primary: first,
      run: () => {
        const quick = w.quickAct;
        if (quick) void app.modal.run({ label: w.action, act: () => quick }, keyOf(w.item));
        else app.modal.open(w.item, { list: 'wait', main: true });
      },
    };
  }
</script>

{#snippet needs()}
  {#if !clear}
    <section aria-label="Waiting for you">
      <h2 class="sr">Waiting for you</h2>
      <div class="surface" class:below={app.mode === 'phone' && actionsBelow(app.width, app.zoom)}>
        {#each waiting as w, i (keyOf(w.item))}
          <ItemRow
            row={{ id: w.item.id, title: w.title, sub: w.subtitle, meta: w.since }}
            item={w.item}
            list="wait"
            tile={tileFor(w.item.module)}
            action={rowAction(w, i === 0)}
          />
        {/each}
      </div>
    </section>
  {/if}
{/snippet}

{#snippet fresh()}
  {#each home?.fresh ?? [] as group (group.module)}
    <section aria-label={group.heading}>
      <div class="sh">
        <h2>{group.heading}</h2>
        <button type="button" class="link" aria-label="Show all {app.nameOf(group.module)}" onclick={() => app.go(group.module)}>Show all</button>
      </div>
      {#each group.rows as r (keyOf(r.item))}
        <ItemRow
          row={{ id: r.item.id, title: r.title, sub: r.subtitle, meta: r.when, unread: true, dot: true }}
          item={r.item}
          list="fresh"
        />
      {:else}
        <p class="quiet">Nothing new.</p>
      {/each}
    </section>
  {/each}
{/snippet}

{#snippet soon()}
  {#if home?.comingUp.length}
    <section aria-label="Coming up">
      <div class="sh"><h2>Coming up</h2></div>
      {#each home.comingUp as c, i (i)}
        {#if c.item}
          {@const item = c.item}
          <button type="button" class="up" aria-haspopup="dialog" onclick={() => open(item)}>
            <span class="d">{shortDate(c.date)}</span><span class="t">{c.title}</span>
          </button>
        {:else}
          <div class="up"><span class="d">{shortDate(c.date)}</span><span class="t">{c.title}</span></div>
        {/if}
      {/each}
    </section>
  {/if}
{/snippet}

{#snippet activity()}
  {#if home?.activity.length}
    <section aria-label="Activity">
      <div class="sh"><h2>Activity</h2></div>
      <div class="compactrow">
        {#each home.activity as a, i (i)}
          <div class="activity">
            {#if a.item}
              <ItemRow row={{ id: a.item.id, title: a.title, sub: a.detail, meta: a.at.slice(11) }} item={a.item} list="activity" tile={tileFor(a.item.module)} />
            {:else}
              <div class="item grow">
                <div class="row">
                  <span class="lead"></span>
                  <div class="hit">
                    <span class="txt"><span class="ti">{a.title}</span><span class="sub">{a.detail}</span></span>
                    <span class="meta">{a.at.slice(11)}</span>
                  </div>
                </div>
              </div>
            {/if}
            {#if a.undo}
              {@const undo = a.undo}
              <button type="button" class="btn plain" disabled={app.offline || (!!a.module && app.locked(a.module))} aria-label="Undo: {a.title}, {a.detail}" onclick={() => app.undoToken(undo)}>Undo</button>
            {/if}
          </div>
        {/each}
      </div>
    </section>
  {/if}
{/snippet}

{#each locked as m (m.id)}
  <div class="banner" role="status"><span class="grow"><b>{app.updateLine(m.name)}</b></span></div>
{/each}

{#each failed as m (m.id)}
  <div class="banner bad" role="alert">
    <span class="grow"><b>{m.name} is not working.</b> {m.status.state === 'failed' ? m.status.reason : ''}</span>
    <button type="button" class="btn" onclick={() => app.openSettings(`module:${m.id}`)}>Open settings</button>
  </div>
{/each}

{#if !installed}
  <div class="empty">
    <h2>Welcome to Talaria</h2>
    <p>No modules are installed yet. When there are some, what needs you will appear here.</p>
  </div>
{:else if !anyOn}
  <div class="empty">
    <h2>No modules are on</h2>
    <p>Turn a module on and it appears here.</p>
    <button type="button" class="btn primary" onclick={() => app.openSettings('modules')}>Choose modules</button>
  </div>
{:else if app.mode === 'phone'}
  <div>
    {@render needs()}
    <MiniFigures />
    {@render fresh()}
    {@render soon()}
    {@render activity()}
  </div>
{:else if clear}
  <div>
    {#if figures}<Figures across />{/if}
    <div class="two">
      <div>{@render fresh()}{@render activity()}</div>
      <div>{@render soon()}</div>
    </div>
  </div>
{:else if app.mode === 'desk'}
  <div class="homegrid" class:solo={!figures}>
    <div class="hmain">
      {@render needs()}
      {@render fresh()}
      {@render soon()}
      {@render activity()}
    </div>
    {#if figures}<Figures />{/if}
  </div>
{:else}
  <div>
    {@render needs()}
    {#if figures}<Figures across />{/if}
    {@render fresh()}
    {@render soon()}
    {@render activity()}
  </div>
{/if}
