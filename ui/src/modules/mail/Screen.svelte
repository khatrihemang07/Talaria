<!--
  Mail's screen: its places, the list, and at the right the summary of the selected row, which an
  open mail takes over. It takes the window; a phone gets one column.
-->
<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import { standing } from './states';
  import List from './List.svelte';
  import Places from './Places.svelte';
  import Reader from './Reader.svelte';
  import Summary from './Summary.svelte';
  import { Screen } from './view.svelte';

  let { host }: { host: ScreenHost } = $props();
  const screen = untrack(() => new Screen(host));

  let width = $state(0);
  /** Room for a summary beside the list. */
  const beside = $derived(!host.phone && (width === 0 || width >= 920));
  const stands = $derived(standing(screen.data, host.onEngine));
  const panel = $derived(
    screen.open ? 'reader' : beside && !screen.hidden && !stands.none && screen.data.overview?.sorting.on !== false ? 'summary' : '',
  );

  $effect.pre(() => {
    void screen.place;
    untrack(() => screen.placed());
  });
  // A mail asked for from Home, Activity or the command menu is shown here.
  $effect(() => {
    const id = screen.view.open;
    if (!id) return;
    untrack(() => {
      const reply = screen.view.reply;
      host.setView({ open: undefined, reply: undefined }, { keepPages: true });
      if (reply) screen.reply(id);
      else screen.show(id);
      // After the shell has put the focus on the place gone to.
      setTimeout(() => document.querySelector<HTMLElement>('.f-panel.reader')?.focus({ preventScroll: true }));
    });
  });
  $effect(() => {
    void [screen.selected, screen.open, screen.hidden, Object.values(screen.unfolded)];
    untrack(() => screen.keep());
  });
  // The rows say what there is to select, however they came to change.
  $effect(() => {
    const list = screen.list;
    if (!list) return;
    const watch = new MutationObserver(() => untrack(() => screen.settle()));
    watch.observe(list, { childList: true, subtree: true });
    untrack(() => screen.settle());
    return () => watch.disconnect();
  });

  // What Back closes here, before it leaves Mail: the shell's drawer and dialogs close first.
  $effect(() => {
    const some =
      !!screen.open ||
      screen.picked.length > 0 ||
      screen.selecting ||
      !!screen.dropping ||
      (host.phone && screen.place !== 'inbox');
    if (some) return untrack(() => host.wayBack(() => void back()));
  });
  function back() {
    if (screen.dropping) screen.dropping = null;
    else if (screen.open) screen.close();
    else if (screen.picked.length || screen.selecting) {
      screen.picked = [];
      screen.selecting = false;
    } else if (host.phone && screen.place !== 'inbox') screen.go('inbox');
    else return false;
    return true;
  }

  function step(by: number) {
    if (screen.open) {
      const next = screen.neighbour(by);
      if (next) {
        screen.show(next);
        void tick().then(() => screen.row(next)?.scrollIntoView?.({ block: 'nearest' }));
      }
      return;
    }
    const order = screen.order();
    const focused = (document.activeElement as HTMLElement | null)?.dataset?.item;
    const at = order.indexOf(focused ?? '');
    const from = at >= 0 ? at : order.indexOf(screen.selected ?? '');
    // The first press goes to the selected row, which the focus is not on yet.
    const to = at < 0 && from >= 0 ? from : Math.max(0, Math.min(order.length - 1, from + by));
    const id = order[to];
    if (!id) return;
    screen.select(id);
    screen.focus(id);
  }

  function keys(e: KeyboardEvent) {
    if (e.defaultPrevented || host.covered) return;
    const target = (e.composedPath()[0] ?? e.target) as HTMLElement;
    const typing = /^(INPUT|TEXTAREA|SELECT)$/.test(target.tagName) || target.isContentEditable;
    const meta = e.metaKey || e.ctrlKey;
    const low = e.key.toLowerCase();
    const take = () => {
      e.preventDefault();
    };
    const reader = () => document.querySelector<HTMLElement>('.f-panel.reader');
    if (e.key === 'Escape') {
      if (typing && screen.open && !screen.dropping) {
        take();
        reader()?.focus({ preventScroll: true });
      } else if (back()) take();
      return;
    }
    if (e.key === 'Enter') {
      // A double or held press must never act on what has just arrived.
      if (e.repeat || host.guarded) return take();
      const main = reader()?.querySelector<HTMLButtonElement>('.f-foot [data-main]');
      const sends = !!main?.dataset.sends;
      if (meta) {
        if (main && !main.disabled && sends) {
          take();
          main.click();
        }
        return;
      }
      if (typing || target.closest?.('button, a[href], summary')) return;
      if (screen.open) {
        if (main && !main.disabled && !sends) {
          take();
          main.click();
        }
      } else if (screen.selected) {
        take();
        screen.row(screen.selected)?.click();
      }
      return;
    }
    if (meta || e.altKey || typing) return;
    const down = low === 'j' || e.key === 'ArrowDown';
    if (down || low === 'k' || e.key === 'ArrowUp') {
      if (target.closest?.('[role="radiogroup"], [role="switch"], [role="separator"]')) return;
      take();
      return step(down ? 1 : -1);
    }
    const run = (work: () => void) => {
      take();
      if (!e.repeat && !host.guarded) work();
    };
    if (e.key === '/') return run(() => screen.go('search'));
    if (low === 'c') return run(() => screen.write());
    if (low === 'x') {
      const id = screen.open ?? screen.selected;
      if (id && !id.startsWith('group:')) run(() => screen.pick(id, e.shiftKey));
      return;
    }
    const ids = screen.targets();
    if (!ids.length) return;
    if (low === 'r') return run(() => screen.reply(ids[0]!));
    if (host.off) return;
    if (low === 'e') run(() => screen.archive(ids));
    else if (e.key === '#') run(() => screen.trash(ids));
    else if (low === 's') run(() => screen.star(ids));
    else if (low === 'v') run(() => screen.move(ids));
  }

  onMount(() => {
    // Ahead of the shell's own keys, which leave alone what was taken.
    window.addEventListener('keydown', keys, true);
    return () => window.removeEventListener('keydown', keys, true);
  });
</script>

<div class="fmail" class:phone={host.phone} class:reading={!!screen.open} class:full={!!screen.open && (screen.wide || !beside)} class:beside={panel === 'summary'} bind:clientWidth={width}>
  {#if !host.phone}<Places {screen} />{/if}
  <div class="f-main">
    <List {screen} {beside} />
    {#if screen.picked.length}
      <div class="f-select" role="toolbar" aria-label="Picked mails">
        <b>{screen.picked.length} picked</b>
        <button type="button" class="btn plain" disabled={host.off} onclick={() => screen.archive()}><Icon name="archive" /><span>Archive</span></button>
        <button type="button" class="btn plain" disabled={host.off} onclick={() => screen.move()}><Icon name="folder" /><span>Move</span></button>
        <button type="button" class="btn plain" disabled={host.off} onclick={() => screen.markUnread()}><Icon name="unread" /><span>Unread</span></button>
        <button type="button" class="btn plain" disabled={host.off} onclick={() => screen.trash()}><Icon name="trash" /><span>Trash</span></button>
        <button type="button" class="link" onclick={() => { screen.picked = []; screen.selecting = false; }}>Clear</button>
      </div>
    {/if}
    {#if screen.open}
      <Reader {screen} id={screen.open} {beside} />
    {:else if panel === 'summary'}
      <Summary {screen} />
    {/if}
  </div>
</div>
