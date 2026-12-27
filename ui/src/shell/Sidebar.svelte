<script lang="ts">
  import Icon from '../lib/design/Icon.svelte';
  import { useApp } from './store.svelte';
  import NavItem from './NavItem.svelte';
  import { dragSidebar, keySidebar, SIDEBAR, type SidebarState, sidebarWidth } from './sidebar';

  const app = useApp();
  /** Where a drag or key press has got to, before it is saved. */
  let dragging = $state<SidebarState | null>(null);
  let tip = $state<{ text: string; left: number; top: number } | null>(null);

  const saved = $derived({
    width: app.settings.sidebarWidth,
    collapsed: app.sidebarCollapsed,
  });
  const now = $derived(dragging ?? saved);
  const width = $derived(sidebarWidth(now, app.mode === 'tablet'));
  const toggle = $derived(now.collapsed ? 'Expand sidebar' : 'Collapse sidebar');

  function save(next: SidebarState) {
    if (app.fills) {
      app.peek = !next.collapsed;
      if (next.width !== app.settings.sidebarWidth) void app.set({ sidebarWidth: next.width });
      return;
    }
    void app.set({ sidebarWidth: next.width, sidebarCollapsed: next.collapsed });
  }
  function move(event: PointerEvent) {
    if (!dragging) return;
    dragging = dragSidebar(dragging, event.clientX);
    const shell = document.getElementById('app');
    shell?.style.setProperty('--sw', `${sidebarWidth(dragging, false)}px`);
    document.body.classList.toggle('is-mini', dragging.collapsed);
  }
  function end() {
    if (!dragging) return;
    document.body.classList.remove('is-drag');
    save(dragging);
    dragging = null;
  }
  function start(event: PointerEvent) {
    event.preventDefault();
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    document.body.classList.add('is-drag');
    dragging = saved;
  }
  function key(event: KeyboardEvent) {
    const next = keySidebar(saved, event.key, app.mode === 'tablet');
    if (!next) return;
    event.preventDefault();
    event.stopPropagation();
    save(next);
  }
  function showTip(text: string, el: HTMLElement) {
    if (!now.collapsed) return;
    const r = el.getBoundingClientRect();
    tip = { text, left: r.right + 10, top: r.top + r.height / 2 - 12 };
  }
  const hideTip = () => {
    tip = null;
  };
  const waitingIn = (place: string) =>
    (app.home?.waiting ?? []).filter((w) => place === 'home' || w.item.module === place).length;
</script>

<!-- Everything here that is not a control drags the window. -->
<aside id="side" aria-label="Sidebar" data-tauri-drag-region="deep">
  <div class="stop" class:host={app.host && app.mac}>
    <button
      type="button"
      class="ibtn"
      id="collapse"
      aria-label={toggle}
      title={app.mac ? `${toggle} ([)` : toggle}
      aria-expanded={!now.collapsed}
      onclick={() => app.toggleSidebar()}
    >
      <Icon name="side" />
    </button>
  </div>
  <nav id="nav" aria-label="Places" data-places>
    {#each app.places as place (place)}
      <NavItem
        {place}
        count={waitingIn(place)}
        current={app.screen === place && !app.find('settings')}
        onclick={() => app.go(place)}
        ontip={showTip}
        onuntip={hideTip}
      />
    {/each}
  </nav>
  <div class="foot">
    <button
      type="button"
      class="nav"
      aria-label={app.themeSwitch.label}
      onclick={(e) => {
        app.toggleTheme();
        showTip(app.themeSwitch.label, e.currentTarget);
      }}
      onmouseenter={(e) => showTip(app.themeSwitch.label, e.currentTarget)}
      onmouseleave={hideTip}
      onfocus={(e) => showTip(app.themeSwitch.label, e.currentTarget)}
      onblur={hideTip}
    >
      <Icon name={app.themeSwitch.icon} />
      <span class="lbl">{app.themeSwitch.label}</span>
    </button>
    <NavItem
      place="settings"
      id="setbtn"
      onclick={() => app.openSettings()}
      ontip={showTip}
      onuntip={hideTip}
    />
    {#if app.engine?.sandbox}<div class="sample">Sample data</div>{/if}
  </div>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  <div
    id="edge"
    role="separator"
    tabindex="0"
    aria-orientation="vertical"
    aria-label="Sidebar width"
    aria-valuemin={SIDEBAR.rail}
    aria-valuemax={SIDEBAR.max}
    aria-valuenow={width}
    onpointerdown={start}
    onpointermove={move}
    onpointerup={end}
    onpointercancel={end}
    ondblclick={() => save({ width: SIDEBAR.initial, collapsed: false })}
    onkeydown={key}
  ></div>
</aside>
{#if tip && now.collapsed}
  <div id="tip" aria-hidden="true" style="left:{tip.left}px;top:{tip.top}px">{tip.text}</div>
{/if}
