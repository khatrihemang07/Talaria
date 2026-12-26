<script lang="ts">
  import { tick, untrack } from 'svelte';
  import Icon from '../lib/design/Icon.svelte';
  import KeyRows from '../shell/KeyRows.svelte';
  import { type Layer, useApp } from '../shell/store.svelte';
  import Dialog from '../shell/Dialog.svelte';
  import { depart, arrive } from '../shell/motion';
  import Toasts from '../shell/Toasts.svelte';
  import PlaceIcon from '../shell/PlaceIcon.svelte';
  import { corePanes, paneName, settingsIndex } from '../shell/settings-index';
  import About from './About.svelte';
  import Ai from './Ai.svelte';
  import Appearance from './Appearance.svelte';
  import Devices from './Devices.svelte';
  import Engine from './Engine.svelte';
  import General from './General.svelte';
  import ModulePage from './ModulePage.svelte';
  import Modules from './Modules.svelte';
  import Privacy from './Privacy.svelte';
  import { provideSaved } from './saved.svelte';

  let { layer }: { layer: Layer } = $props();
  const app = useApp();
  provideSaved();

  let query = $state('');
  let element = $state<HTMLElement>();
  const phone = $derived(app.mode === 'phone');
  const core = $derived(corePanes(app));
  // A pane this device does not have falls back to the first one it does.
  const pane = $derived.by(() => {
    const asked = app.settingsPane;
    if (!asked) return phone ? '' : core[0]!.id;
    if (asked.startsWith('module:') || (asked === 'modules' && !app.noEngine)) return asked;
    return core.some((p) => p.id === asked) ? asked : core[0]!.id;
  });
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
  // On a phone, coming back by either Back returns to the row that was left.
  let left = '';
  $effect(() => {
    const now = pane;
    untrack(() => {
      if (phone && left && !now) focus(`[data-nav="${left}"]`);
      left = now;
    });
  });
  /** Going back, a pane slides away. One that another replaces waits under it. */
  function leave(node: HTMLElement) {
    if (!pane) return depart(node, { look: 'push' });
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
  <button type="button" class="nav" aria-current={pane === id && !phone ? 'page' : undefined} data-nav={id} onclick={() => show(id)}>
    {#if module}<PlaceIcon place={module} />{/if}
    <span>{name}</span>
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
      if (e.key === 'Enter' && first) jump(first.pane, first.name);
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
    {#if !app.noEngine}
      <h4>Modules</h4>
      <div class="group">
        {@render navButton('modules', 'All modules')}
        {#each app.modules as m (m.id)}{@render navButton(`module:${m.id}`, m.name, m.id)}{/each}
      </div>
    {/if}
  {/if}
{/snippet}

{#snippet body(pane: string)}
  <div class="sbody">
    {#key pane}
      {#if pane === 'general'}<General />
      {:else if pane === 'appearance'}<Appearance />
      {:else if pane === 'engine'}<Engine />
      {:else if pane === 'ai'}<Ai />
      {:else if pane === 'devices'}<Devices />
      {:else if pane === 'privacy'}<Privacy />
      {:else if pane === 'shortcuts'}<div class="group"><KeyRows /></div>
      {:else if pane === 'about'}<About />
      {:else if pane === 'modules'}<Modules />
      {:else}<ModulePage id={pane.slice('module:'.length)} />{/if}
    {/key}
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
      {#each pane ? [pane] : [] as shown (shown)}
        <div class="spane" data-pane={shown} in:arrive={{ look: 'push' }} out:leave>
          <div class="shead">
            <button type="button" class="ibtn" aria-label="Back to Settings" onclick={() => (app.settingsPane = '')}><Icon name="back" /></button>
            <h2>{paneName(app, shown)}</h2>
          </div>
          {@render body(shown)}
        </div>
      {/each}
    </div>
  {:else}
    <div class="snav">{@render list()}</div>
    <div class="spane">
      <div class="shead"><h2>{paneName(app, pane)}</h2><button type="button" class="btn" onclick={() => app.close(layer)}>Done</button></div>
      {@render body(pane)}
      {#if app.toastSheet === 'settings'}<Toasts inline />{/if}
    </div>
  {/if}
  {#if phone && app.toastSheet === 'settings'}<Toasts inline />{/if}
</Dialog>
