<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import { slide } from 'svelte/transition';
  import Activity from '../home/Activity.svelte';
  import Home from '../home/Home.svelte';
  import type { Client } from '../lib/client/client';
  import type { UiModule } from '../lib/modules/types';
  import Settings from '../settings/Settings.svelte';
  import { isHandheld } from './layout';
  import { App, provideApp } from './store.svelte';
  import AddDevice from './AddDevice.svelte';
  import Band from './Band.svelte';
  import CommandMenu from './CommandMenu.svelte';
  import { chromeScale, TEXT_SIZES, textZoom } from './fit';
  import Confirm from './Confirm.svelte';
  import { announceTheme, backHistory, trackKeyboard } from './host';
  import { rememberTextSize, rememberTheme } from './theme';
  import { onKey } from './keys';
  import Menu from './Menu.svelte';
  import Modal from './Modal.svelte';
  import ItemPage from './ItemPage.svelte';
  import ModuleBars from './ModuleBars.svelte';
  import Panel from './Panel.svelte';
  import Fab from './Fab.svelte';
  import ModuleScreen from './ModuleScreen.svelte';
  import { calm } from './motion';
  import NoEngine from './NoEngine.svelte';
  import { scrollingBars } from './scrolling';
  import Shortcuts from './Shortcuts.svelte';
  import Sidebar from './Sidebar.svelte';
  import { sidebarWidth } from './sidebar';
  import States from './States.svelte';
  import Tabs from './Tabs.svelte';
  import Toasts from './Toasts.svelte';
  import Why from './Why.svelte';

  let { client, registry, host = false }: { client: Client; registry: UiModule[]; host?: boolean } =
    $props();

  const app = untrack(() => new App(client, registry, { host }));
  provideApp(app);
  app.width = window.innerWidth;
  app.handheld = isHandheld(window);

  let under = $state(false);
  let mainWidth = $state(0);
  let mainHeight = $state(0);
  const width = $derived(sidebarWidth(
    { width: app.settings.sidebarWidth, collapsed: app.sidebarCollapsed },
    app.mode === 'tablet',
  ));
  const ready = $derived(!app.loading && !app.error);
  const sample = $derived.by(() => {
    if (app.device.role === 'samples') return 'Sample data on this phone';
    if (!app.engine?.sandbox) return null;
    return app.isCompanion ? 'Sample data from your Mac’s Sandbox' : 'Sample data';
  });
  const active = $derived(app.screen !== 'home' && app.places.includes(app.screen));
  const phone = $derived(app.mode === 'phone');

  let scroller = $state<HTMLElement>();
  let seen = untrack(() => app.screen);
  /** Restarts the fade a new place comes in with. */
  $effect(() => {
    const place = app.page ? `${app.page.module}:${app.page.id}` : app.screen;
    if (place === seen || !scroller) return;
    seen = place;
    scroller.classList.remove('enter');
    void scroller.offsetWidth;
    scroller.classList.add('enter');
  });

  $effect(() => {
    const classes = document.body.classList;
    classes.toggle('is-phone', app.mode === 'phone');
    classes.toggle('is-side', app.sideways);
    classes.toggle('is-tablet', app.mode === 'tablet');
    classes.toggle('is-mini', app.sidebarCollapsed && app.mode !== 'phone');
    classes.toggle('is-narrow', app.screen === 'home' && app.settings.figuresCollapsed);
    classes.toggle('is-behind', app.mode === 'phone' && !!app.find('settings'));
  });
  $effect(() => {
    // Until the settings arrive, keep what was painted first.
    if (app.loading || app.error) return;
    const root = document.documentElement;
    root.setAttribute('data-theme', app.theme);
    root.setAttribute('data-tod', app.light);
    rememberTheme(app.theme);
    announceTheme(app.theme);
  });
  // The Android app's fields may be smaller than a browser's, which zooms in on small ones.
  $effect(() => {
    document.documentElement.setAttribute('data-platform', app.device.platform);
  });
  $effect(() => {
    if (app.loading || app.error) return;
    const size = app.textSize;
    document.documentElement.setAttribute('data-text', size);
    rememberTextSize(size);
    untrack(measureText);
  });

  /**
   * Nothing is drawn or announced until the navigation is known, so it never pops in; after a
   * second it is shown as it stands. The Mac keeps its window hidden until told.
   */
  const LONGEST_WAIT = 1000;
  let waited = $state(false);
  let settled = $state(false);
  $effect(() => {
    // Once shown it stays shown, through any later reload.
    if (!app.loading || app.error || waited) settled = true;
  });
  // A timer, not a frame callback: a hidden window draws no frames.
  $effect(() => {
    if (settled) setTimeout(() => client.shown());
  });

  $effect(() => {
    if (app.away || app.error) return untrack(() => app.recheck());
  });

  /** How long a saved copy stands unchecked before that is said. */
  const UNSAID = 1500;
  $effect(() => {
    if (!app.unchecked) return;
    const timer = setTimeout(() => {
      app.overdue = true;
    }, UNSAID);
    return () => {
      clearTimeout(timer);
      app.overdue = false;
    };
  });

  /** One banner for both: the Mac turning out to be away changes its words, not its place. */
  const waitingOnMac = $derived(app.isCompanion && app.explains);
  let mark = $state<HTMLElement>();
  let banner = false;
  // Coming or going, it leaves what is read below it where it was, unless it is itself in view.
  $effect.pre(() => {
    const changed = waitingOnMac !== banner;
    banner = waitingOnMac;
    const at = mark;
    if (!changed || !at || !scroller) return;
    const before = at.getBoundingClientRect().top;
    if (before >= scroller.getBoundingClientRect().top) return;
    const box = scroller;
    void tick().then(() => {
      if (at.isConnected) box.scrollTop += at.getBoundingClientRect().top - before;
    });
  });

  /** It folds away where it can be seen to; out of sight it simply goes. */
  function fold(node: Element) {
    const seen = !!scroller && node.getBoundingClientRect().bottom > scroller.getBoundingClientRect().top;
    return slide(node, { duration: seen && !calm() ? 160 : 0 });
  }

  const back = backHistory(app);
  $effect(() => {
    if (app.canGoBack) untrack(back.hold);
  });

  onMount(() => {
    const longest = setTimeout(() => {
      waited = true;
    }, LONGEST_WAIT);
    measureText();
    window.talaria = { handleBack: () => app.handleBack(), theme: app.theme };
    const stop = app.start();
    const untrackKeyboard = trackKeyboard();
    const unscroll = scrollingBars(document);
    const dark = window.matchMedia?.('(prefers-color-scheme: dark)');
    const scheme = () => {
      app.darkSystem = dark?.matches ?? false;
    };
    scheme();
    dark?.addEventListener('change', scheme);
    requestAnimationFrame(() => document.body.classList.add('is-anim'));
    return () => {
      clearTimeout(longest);
      stop();
      back.stop();
      untrackKeyboard();
      unscroll();
      dark?.removeEventListener('change', scheme);
      app.toasts.dismiss();
      document.documentElement.removeAttribute('data-large');
      delete window.talaria;
      document.body.className = '';
    };
  });

  /**
   * A second press after an action must not land on whatever has moved under the pointer: the
   * scrim, the close button or the next row.
   */
  function guard(event: MouseEvent) {
    // Keys press with no click count, and are guarded where they are handled.
    if (event.detail > 0 && app.modal.guarded) {
      event.preventDefault();
      event.stopImmediatePropagation();
      return;
    }
    app.pressed = event.target instanceof Element ? event.target.closest('button') : null;
  }

  /** A file dropped where nothing takes it must not replace the app with itself. */
  function keepFiles(event: DragEvent) {
    if (!event.defaultPrevented && event.dataTransfer?.types.includes('Files')) {
      event.preventDefault();
    }
  }

  function measureText() {
    const system = textZoom();
    app.zoom = system * TEXT_SIZES[app.textSize];
    const { style } = document.documentElement;
    style.setProperty('--chrome-scale', String(chromeScale(app.zoom, system)));
    // 12px on the screen, however the system scales it.
    style.setProperty('--chrome-min', `${12 / system}px`);
    // Where a line holds few words, layouts stack. CSS cannot tell: the system's text size does
    // not move what it reckons in em.
    document.documentElement.toggleAttribute('data-large', app.zoom >= 1.5);
    // For what is drawn round words and must grow with them, such as initials in a circle.
    style.setProperty('--zoom', String(app.zoom));
  }

  function resized() {
    measureText();
    const before = app.mode;
    app.width = window.innerWidth;
    app.handheld = isHandheld(window);
    if (app.mode !== before) app.closeMenu();
  }
</script>

<svelte:window ondragover={keepFiles} ondrop={keepFiles} onclickcapture={guard} ontouchstartcapture={() => (document.documentElement.dataset.touched = 'yes')} onresize={resized} onkeydown={(e) => {
  // Typing on a screen's keyboard says nothing about how the user gets about.
  if (e.key === 'Tab' || e.key.startsWith('Arrow') || e.key === 'Escape') delete document.documentElement.dataset.touched;
  // A change made by a shortcut is no button's doing.
  app.pressed = null;
  onKey(app, e);
  // The keyboard's Search key has nothing left to do but put the keyboard away.
  if (app.mode === 'phone' && e.key === 'Enter' && e.target instanceof HTMLInputElement && e.target.type === 'search') e.target.blur();
}} />

<div id="app" style="--sw:{width}px" style:visibility={settled ? null : 'hidden'} inert={app.layers.length > 0}>
  {#if app.mode !== 'phone'}<Sidebar />{/if}
  <main id="main" bind:clientWidth={mainWidth} bind:clientHeight={mainHeight}>
    {#if !phone && !app.fills}<Band {mainWidth} {mainHeight} />{/if}
    <div
      id="scroll"
      class:under={under && !phone && !app.fills}
      class:fills={app.fills}
      bind:this={scroller}
      onscroll={(e) => (under = e.currentTarget.scrollTop > 2)}
    >
      <!-- On a phone the header scrolls away with the content. -->
      {#if phone && !app.fills}<Band {mainWidth} {mainHeight} />{/if}
      <div id="col">
        {#if ready}
          {#if waitingOnMac}
            <div class="banner" role="status" out:fold>
              {#if app.away}
                <span class="grow"><b>Your Mac is not answering.</b> Showing what was here {app.age}. Changes are off.</span>
                <div class="actions">
                  <button type="button" class="btn" onclick={() => app.tryAgain()}>Try again</button>
                  <button type="button" class="btn plain" onclick={() => app.open({ kind: 'why' })}>Why?</button>
                </div>
              {:else}
                <span class="grow"><b>Checking with your Mac.</b> Showing what was here {app.age}. Changes are off until it answers.</span>
              {/if}
            </div>
          {:else if app.away}
            <div class="banner" role="status">
              <span class="grow"><b>Could not reach the engine.</b> Showing what was last known, from {app.age}. Changes are off.</span>
              <button type="button" class="btn" onclick={() => app.refresh()}>Retry</button>
            </div>
          {/if}
          <div bind:this={mark}></div>
          {#if app.engine?.notice && app.screen === 'home'}
            <div class="banner" role="status"><span class="grow">{app.engine.notice}</span></div>
          {/if}
          {#if app.noEngine}
            <NoEngine />
          {:else if app.outdated}
            <div class="empty">
              <h2>{app.updateLine('it with your Mac')}</h2>
              <p>The two no longer speak the same way, so nothing can be shown until then.</p>
            </div>
          {:else if app.screen === 'activity'}
            <Activity />
          {:else if active && app.page}
            {#key app.page.id}<ItemPage ref={app.page} />{/key}
          {:else if active}
            <ModuleScreen id={app.screen} />
          {:else}
            <Home />
          {/if}
        {:else}
          <States />
        {/if}
        {#if app.mode === 'phone' && sample}<div class="sample">{sample}</div>{/if}
      </div>
    </div>
    <ModuleBars />
  </main>
  {#if phone}<Fab /><Tabs />{/if}
</div>

{#each app.layers as layer (layer.id)}
  {#if layer.kind === 'item'}
    <Modal {layer} />
  {:else if layer.kind === 'panel'}
    <Panel {layer} />
  {:else if layer.kind === 'settings'}
    <Settings {layer} />
  {:else if layer.kind === 'find'}
    <CommandMenu {layer} />
  {:else if layer.kind === 'menu'}
    <Menu {layer} />
  {:else if layer.kind === 'confirm'}
    <Confirm {layer} />
  {:else if layer.kind === 'why'}
    <Why {layer} />
  {:else if layer.kind === 'adddevice'}
    <AddDevice {layer} />
  {:else}
    <Shortcuts {layer} />
  {/if}
{/each}

<!-- Over a dialog it is centred on the window. -->
{#if !app.toastSheet}<Toasts sidebar={phone || app.layers.length ? 0 : width} />{/if}
