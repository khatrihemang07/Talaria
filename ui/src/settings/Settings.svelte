<script lang="ts">
  import { tick } from 'svelte';
  import Icon from '../lib/design/Icon.svelte';
  import KeyRows from '../shell/KeyRows.svelte';
  import { type Layer, useApp } from '../shell/store.svelte';
  import Dialog from '../shell/Dialog.svelte';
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

  async function show(id: string) {
    app.settingsPane = id;
    await tick();
    element?.querySelector<HTMLElement>(phone ? '.shead button' : `[data-nav="${id}"]`)?.focus();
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

{#snippet body()}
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

{#snippet done()}
  <button type="button" class="btn" onclick={() => app.close(layer)}>Done</button>
{/snippet}

<Dialog {layer} kind="settings" label="Settings" bind:element>
  {#if phone && !pane}
    <div class="shead"><h1 style="flex:1;padding-left:4px">Settings</h1>{@render done()}</div>
    <div class="snav">
      {@render list()}
      {#if app.engine?.sandbox}<div class="sample">Sample data</div>{/if}
    </div>
  {:else if phone}
    <div class="spane push">
      <div class="shead">
        <button type="button" class="ibtn" aria-label="Back to Settings" onclick={() => (app.settingsPane = '')}><Icon name="back" /></button>
        <h2>{paneName(app, pane)}</h2>
        {@render done()}
      </div>
      {@render body()}
    </div>
  {:else}
    <div class="snav">{@render list()}</div>
    <div class="spane">
      <div class="shead"><h2>{paneName(app, pane)}</h2>{@render done()}</div>
      {@render body()}
    </div>
  {/if}
  {#if app.toastSheet === 'settings'}<Toasts inline />{/if}
</Dialog>
