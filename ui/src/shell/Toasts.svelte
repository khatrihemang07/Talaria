<script lang="ts">
  import Icon from '../lib/design/Icon.svelte';
  import { type Claim, claim, closes, type Point, speed, turns } from './drag';
  import { calm } from './motion';
  import { useApp } from './store.svelte';

  let { sidebar = 0, inline = false }: { sidebar?: number; inline?: boolean } = $props();
  const app = useApp();
  const toast = $derived(app.toasts.current);

  /** How far two fingers move over it before it goes. */
  const SPUN = 60;

  let height = $state(0);
  $effect(() => {
    if (!inline) document.documentElement.style.setProperty('--toast-h', `${height}px`);
  });

  /** A short rise and fade in, and the same way out, from as faded as a drag left it. */
  function rise(node: HTMLElement) {
    const most = Number(node.style.opacity || 1);
    return {
      duration: calm() ? 0 : 180,
      css: (t: number) => `opacity: ${t * most}; translate: 0 ${(1 - t) * 12}px`,
    };
  }

  /** Dragged sideways or down it goes; it waits while hovered, focused or held. */
  function swipe(node: HTMLElement) {
    let start: { x: number; y: number } | null = null;
    let doing: Claim | null = null;
    let distance = 0;
    let trail: Point[] = [];
    let over = false;
    let spun = 0;
    let idle: ReturnType<typeof setTimeout> | undefined;

    const rest = () => {
      if (!over && !start && !node.contains(document.activeElement)) app.toasts.hold();
    };
    const put = (x: number, y: number, faded: number) => {
      node.style.transition = 'none';
      node.style.transform = `translate(${x}px, ${y}px)`;
      node.style.opacity = String(Math.max(0, 1 - faded));
    };
    const back = () => {
      node.style.transition = calm() ? '' : 'transform 0.2s var(--ease), opacity 0.2s';
      node.style.transform = '';
      node.style.opacity = '';
    };

    const down = (e: PointerEvent) => {
      // A press on a button is never the start of a drag.
      if (!e.isPrimary || e.button > 0 || (e.target as Element).closest('button')) return;
      start = { x: e.clientX, y: e.clientY };
      doing = null;
      distance = 0;
      trail = [];
      app.toasts.pause();
    };
    const move = (e: PointerEvent) => {
      if (!start || !e.isPrimary) return;
      const dx = e.clientX - start.x;
      const dy = e.clientY - start.y;
      if (!doing) {
        // 'page' is sideways and 'close' is down; both send it away.
        doing = claim({ dx, dy, atTop: true, typing: false, paged: true });
        if (doing === 'leave') start = null;
        else if (doing) {
          node.setPointerCapture(e.pointerId);
          start = { x: e.clientX, y: e.clientY };
        }
        return;
      }
      const sideways = doing === 'page';
      distance = sideways ? dx : Math.max(0, dy);
      trail = [...trail.slice(-12), { time: e.timeStamp, at: distance }];
      const far = sideways ? node.offsetWidth : node.offsetHeight * 2;
      put(sideways ? distance : 0, sideways ? 0 : distance, Math.abs(distance) / (far || 1));
    };
    const up = (e: PointerEvent) => {
      if (!start || !e.isPrimary) return;
      start = null;
      const end = { distance, speed: speed(trail, e.timeStamp) };
      const gone =
        doing === 'page'
          ? turns({ ...end, width: node.offsetWidth }) !== 0
          : doing === 'close' && closes({ ...end, height: node.offsetHeight });
      if (gone) app.toasts.dismiss();
      else {
        back();
        rest();
      }
    };
    const cancel = () => {
      start = null;
      back();
      rest();
    };
    const enter = (e: PointerEvent) => {
      // A finger has no hover, and Android leaves one stuck after a tap.
      if (e.pointerType === 'touch') return;
      over = true;
      app.toasts.pause();
    };
    const leave = () => {
      over = false;
      rest();
    };
    const wheel = (e: WheelEvent) => {
      if (Math.abs(e.deltaX) <= Math.abs(e.deltaY)) return;
      e.preventDefault();
      spun += e.deltaX;
      clearTimeout(idle);
      if (Math.abs(spun) > SPUN) return app.toasts.dismiss();
      put(-spun, 0, Math.abs(spun) / (SPUN * 2));
      idle = setTimeout(() => {
        spun = 0;
        back();
      }, 150);
    };
    const pause = () => app.toasts.pause();
    // The sheet around it must not take the same finger to pull or turn itself.
    const keep = (e: Event) => e.stopPropagation();

    const listeners = {
      pointerdown: down,
      pointermove: move,
      pointerup: up,
      pointercancel: cancel,
      pointerenter: enter,
      pointerleave: leave,
      focusin: pause,
      focusout: rest,
      touchstart: keep,
    } as unknown as Record<string, EventListener>;
    for (const [type, listener] of Object.entries(listeners)) node.addEventListener(type, listener);
    node.addEventListener('wheel', wheel, { passive: false });
    return {
      destroy() {
        clearTimeout(idle);
        // Shown somewhere else from now on, where nothing holds it.
        if (app.toasts.current) app.toasts.hold();
        for (const [type, listener] of Object.entries(listeners))
          node.removeEventListener(type, listener);
        node.removeEventListener('wheel', wheel);
      },
    };
  }
</script>

<div class="toasts" class:inline style="--sw:{sidebar}px" role="status" aria-live="polite" bind:offsetHeight={height}>
  {#if toast}
    {#key toast.id}
      <div class="toast" use:swipe transition:rise>
        <span>{toast.message}</span>
        {#if toast.undo}
          {@const undo = toast.undo}
          <button type="button" onclick={undo}>Undo</button>
        {/if}
        {#if toast.also}
          <button type="button" onclick={toast.also.run}>{toast.also.label}</button>
        {/if}
        <!-- On a phone a swipe does it; a screen reader still needs the button. -->
        <button type="button" class="dismiss" class:sr={app.mode === 'phone'} tabindex={app.mode === 'phone' ? -1 : undefined} aria-label="Dismiss" onclick={() => app.toasts.dismiss()}>
          <Icon name="close" />
        </button>
      </div>
    {/key}
  {/if}
</div>
