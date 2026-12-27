<script lang="ts">
  import Icon from '../lib/design/Icon.svelte';
  import { newMenu } from './new-menu';
  import { useApp } from './store.svelte';

  /** Further than this against the way it was going shows or hides the button. */
  const TURN = 12;
  const NEAR_TOP = 24;

  const app = useApp();
  const home = $derived(app.screen === 'home' || !app.places.includes(app.screen));
  const item = $derived(
    home || app.broken[app.screen]
      ? undefined
      : app.newItems.find((n) => n.module === app.screen),
  );
  // Activity is a record to read, not a place to add to.
  const shown = $derived(
    app.screen !== 'activity' && !app.page && (home ? app.newItems.length > 0 : !!item),
  );
  const toast = $derived(!!app.toasts.current && !app.toastSheet);

  let away = $state(false);
  /** The place last scrolled, and how far it got before turning back. */
  let place = '';
  let turn = 0;

  function scrolled(event: Event) {
    // A screen that takes the window scrolls in a pane of its own, inside the scroller.
    const y = (event.target as HTMLElement).scrollTop;
    // A new place is put where it was left, which is not a scroll.
    if (place !== app.screen || y < NEAR_TOP) {
      place = app.screen;
      away = false;
      turn = y;
    } else if (Math.abs(y - turn) > TURN && y > turn !== away) {
      away = y > turn;
      turn = y;
    } else turn = away ? Math.max(turn, y) : Math.min(turn, y);
  }

  $effect(() => {
    void app.screen;
    away = false;
  });
  $effect(() => {
    const scroller = document.getElementById('scroll');
    scroller?.addEventListener('scroll', scrolled, { passive: true, capture: true });
    return () => scroller?.removeEventListener('scroll', scrolled, { capture: true });
  });

  function press(event: MouseEvent & { currentTarget: HTMLElement }) {
    if (app.offline) app.toasts.show(app.offlineReason);
    else if (item) app.modal.open({ module: item.module, id: item.id });
    else newMenu(app, event.currentTarget);
  }
</script>

{#if shown}
  <div class="fabslot">
    <button
      type="button"
      class="fab"
      class:away
      class:raised={toast}
      id="newbtn"
      inert={away}
      aria-haspopup={item ? 'dialog' : 'menu'}
      aria-label={item?.label ?? 'New'}
      aria-disabled={app.offline || undefined}
      title={app.offline ? app.offlineReason : undefined}
      onclick={press}
    >
      <Icon name="plus" /><span>{item ? (item.short ?? item.label) : 'New'}</span>
    </button>
  </div>
{/if}
