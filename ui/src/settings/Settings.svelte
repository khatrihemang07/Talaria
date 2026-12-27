<script lang="ts">
  import { tick, untrack } from 'svelte';
  import Icon from '../lib/design/Icon.svelte';
  import { type Layer, useApp } from '../shell/store.svelte';
  import Dialog from '../shell/Dialog.svelte';
  import { depart, arrive } from '../shell/motion';
  import Toasts from '../shell/Toasts.svelte';
  import PlaceIcon from '../shell/PlaceIcon.svelte';
  import {
    corePanes,
    modulePane,
    paneName,
    parsePane,
    resolvePane,
    settingsIndex,
  } from '../shell/settings-index';
  import Ai from './Ai.svelte';
  import Appearance from './Appearance.svelte';
  import Data from './Data.svelte';
  import Devices from './Devices.svelte';
  import General from './General.svelte';
  import ModulePage from './ModulePage.svelte';
  import { provideSaved } from './saved.svelte';

  let { layer }: { layer: Layer } = $props();
  const app = useApp();
  provideSaved();

  let query = $state('');
  let element = $state<HTMLElement>();
  const phone = $derived(app.mode === 'phone');
  const core = $derived(corePanes(app));
  const pane = $derived(resolvePane(app, app.settingsPane));
  const page = $derived(parsePane(pane).page);
  /** On a phone a page stays under its subpage, as the list stays under a page. */
  const stack = $derived(!pane ? [] : pane === page ? [page] : [page, pane]);
  const hits = $derived.by(() => {
    const q = query.trim().toLowerCase();
    return q ? settingsIndex(app).filter((s) => `${s.name} ${s.paneName}`.toLowerCase().includes(q)) : [];
  });

  const focus = (selector: string) =>
    element?.querySelector<HTMLElement>(selector)?.focus({ preventScroll: true });
  async function show(id: string) {
    app.settingsPane = id;
    await tick();
    focus(phone ? `[data-pane="${id}"] .shead button` : `[data-nav="${id}"]`);
  }
  /** The pane on top. */
  const shown = () => element?.querySelector<HTMLElement>('.spane:not(.under)');
  // A mark belongs to the pane it was made for: left behind, it would light up on the way back.
  let marking: { pane: string; mark: string | null } | null = null;
  $effect(() => {
    const now = pane;
    const mark = app.settingsMark;
    untrack(() => {
      if (marking && now !== marking.pane && mark === marking.mark) app.settingsMark = null;
      marking = { pane: now, mark };
    });
  });
  // Into a subpage the focus goes to its Back; coming out, by any way, to the row that was left.
  let left = '';
  $effect(() => {
    const now = pane;
    untrack(() => {
      const was = left;
      left = now;
      app.settingsReturned = !!parsePane(was).sub && parsePane(was).page === now;
      if (!was) return;
      if (phone && !now) return focus(`[data-nav="${parsePane(was).page}"]`);
      const into = !!parsePane(now).sub;
      const out = app.settingsReturned;
      if (!into && !out) return;
      void tick().then(() => {
        const at = document.activeElement;
        // Chosen in the list, or already in the pane, as at a row search marked.
        if (at?.matches('[data-nav]') || (into && shown()?.contains(at))) return;
        shown()?.querySelector<HTMLElement>(into ? '[data-back]' : `[data-sub="${was}"]`)?.focus();
      });
    });
  });
  /** Going back, a pane slides away. One that another replaces waits under it. */
  function leave(node: HTMLElement) {
    const gone = node.dataset.pane!;
    const back = !pane || (parsePane(gone).sub && parsePane(gone).page === pane);
    if (back) return depart(node, { look: 'push' });
    node.style.zIndex = '0';
    return { duration: arrive(node, { look: 'push' }).duration };
  }
  function jump(to: string, name: string) {
    query = '';
    app.settingsMark = name;
    app.settingsPane = to;
  }
</script>

{#snippet navButton(id: string, name: string, module?: string)}
  <button type="button" class="nav" aria-current={page === id && !phone ? 'page' : undefined} data-nav={id} onclick={() => show(id)}>
    {#if module}<PlaceIcon place={module} />{/if}
    <span class="grow">{name}</span>
    {#if module && app.info(module)?.status.state === 'off'}<span class="sub">Off</span>{/if}
    {#if phone}<span class="chev"><Icon name="chevron" /></span>{/if}
  </button>
{/snippet}

{#snippet list()}
  <input
    class="field"
    type="search"
    autocomplete="off"
    enterkeyhint="search"
    placeholder="Search settings"
    aria-label="Search settings"
    bind:value={query}
    onkeydown={(e) => {
      const first = hits[0];
      if (e.key !== 'Enter' || !first) return;
      // The focus moves at once, and this Enter would go on to press what it lands on.
      e.preventDefault();
      jump(first.pane, first.name);
    }}
  />
  {#if query.trim()}
    <div class="group">
      {#each hits as s (s.pane + s.name)}
        <button type="button" class="nav" style="height:auto;padding:6px 10px" onclick={() => jump(s.pane, s.name)}>
          <span class="txt"><span>{s.name}</span><span class="sub">{s.paneName}</span></span>
        </button>
      {:else}
        <p class="quiet">No settings match.</p>
      {/each}
    </div>
  {:else}
    <div class="group">
      {#each core as p (p.id)}{@render navButton(p.id, p.name)}{/each}
    </div>
    {#if !app.noEngine && app.modules.length}
      <h4>Modules</h4>
      <div class="group">
        {#each app.modules as m (m.id)}{@render navButton(modulePane(m.id), m.name, m.id)}{/each}
      </div>
    {/if}
  {/if}
{/snippet}

{#snippet body(shown: string)}
  {@const at = parsePane(shown)}
  <div class="sbody">
    {#if at.page === 'general'}<General sub={at.sub} />
    {:else if at.page === 'appearance'}<Appearance />
    {:else if at.page === 'ai'}<Ai sub={at.sub} />
    {:else if at.page === 'devices'}<Devices />
    {:else if at.page === 'data'}<Data />
    {:else}<ModulePage id={at.page.slice('module:'.length)} subpage={at.sub} />{/if}
  </div>
{/snippet}

<Dialog {layer} kind="settings" label="Settings" bind:element>
  {#if phone}
    <!-- The list stays under an open pane, so going back uncovers it as it was. -->
    <div class="sstack">
      <div class="slist" inert={!!pane}>
        <div class="shead">
          <button type="button" class="ibtn" aria-label="Close Settings" onclick={() => app.close(layer)}><Icon name="back" /></button>
          <h1>Settings</h1>
        </div>
        <div class="snav">
          {@render list()}
          {#if app.engine?.sandbox}<div class="sample">Sample data</div>{/if}
        </div>
      </div>
      {#each stack as at (at)}
        <div class="spane" class:under={at !== pane} inert={at !== pane} data-pane={at} in:arrive={{ look: 'push' }} out:leave>
          <div class="shead">
            <button type="button" class="ibtn" data-back aria-label="Back to {at === page ? 'Settings' : paneName(app, page)}" onclick={() => (app.settingsPane = at === page ? '' : page)}><Icon name="back" /></button>
            <h2>{paneName(app, at)}</h2>
          </div>
          {@render body(at)}
        </div>
      {/each}
    </div>
  {:else}
    <div class="snav">{@render list()}</div>
    <div class="spane">
      <div class="shead">
        {#if pane !== page}
          <button type="button" class="ibtn" data-back aria-label="Back to {paneName(app, page)}" onclick={() => (app.settingsPane = page)}><Icon name="back" /></button>
        {/if}
        <h2>{paneName(app, pane)}</h2><button type="button" class="btn" onclick={() => app.close(layer)}>Done</button>
      </div>
      <!-- Keyed whole, so a subpage does not start where its page was scrolled to. -->
      {#key pane}{@render body(pane)}{/key}
      {#if app.toastSheet === 'settings'}<Toasts inline />{/if}
    </div>
  {/if}
  {#if phone && app.toastSheet === 'settings'}<Toasts inline />{/if}
</Dialog>
