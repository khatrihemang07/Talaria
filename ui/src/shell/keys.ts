/** Every keyboard shortcut, in one place. */

import { refOf } from './modal-controller.svelte';
import { newMenu } from './new-menu';
import type { App } from './store.svelte';

const typing = (t: EventTarget | null) =>
  t instanceof HTMLElement && (/^(INPUT|TEXTAREA|SELECT)$/.test(t.tagName) || t.isContentEditable);

const within = (t: EventTarget | null, selector: string) =>
  t instanceof Element ? t.closest<HTMLElement>(selector) : null;

/** Where the key was pressed, even inside a mail's shadow root. */
const aim = (e: KeyboardEvent) => e.composedPath()[0] ?? e.target;

const FOCUSABLE = 'button, input, select, textarea, a[href], summary, [tabindex], [data-shadow]';
/** What Tab reaches, a mail's links included. */
const focusables = (root: ParentNode | null): HTMLElement[] =>
  root
    ? [...root.querySelectorAll<HTMLElement>(FOCUSABLE)].flatMap((x) => {
        if (x.closest('[hidden], [inert]')) return [];
        // What a closed group holds cannot take focus: Tab would stay where it is.
        if (x.matches('details:not([open]) *') && !x.matches('details > summary')) return [];
        if (x.shadowRoot) return focusables(x.shadowRoot);
        return !x.matches(':disabled') && x.tabIndex >= 0 ? [x] : [];
      })
    : [];

const focused = () => {
  let at = document.activeElement;
  while (at?.shadowRoot?.activeElement) at = at.shadowRoot.activeElement;
  return at as HTMLElement;
};

const move = (list: HTMLElement[], by: number) => {
  const at = list.indexOf(focused());
  const next = at < 0 ? (by > 0 ? 0 : list.length - 1) : (at + by + list.length) % list.length;
  list[next]?.focus();
};

function inModal(app: App, e: KeyboardEvent) {
  const { modal } = app;
  const target = aim(e);
  const meta = e.metaKey || e.ctrlKey;
  const low = e.key.toLowerCase();
  if (e.key === 'Enter') {
    // A double or held press must never act on the item that has just arrived.
    if (e.repeat || modal.guarded) return e.preventDefault();
    if (!meta && (typing(target) || within(target, 'button, a[href], summary'))) return;
    const main = document.querySelector<HTMLButtonElement>('#modal .mf [data-main]');
    if (main && !main.disabled && (meta || !main.dataset.deliberate)) {
      e.preventDefault();
      main.click();
    }
    return;
  }
  if (meta || e.altKey || typing(target)) return;
  const forward = low === 'j' || e.key === 'ArrowDown' || e.key === 'ArrowRight';
  const back = low === 'k' || e.key === 'ArrowUp' || e.key === 'ArrowLeft';
  // Arrows inside a radio group move within it.
  if (within(target, '[role="radiogroup"], [role="switch"]') && e.key.startsWith('Arrow')) return;
  if (forward || back) {
    e.preventDefault();
    return modal.step(forward ? 1 : -1);
  }
  const action = modal.view()?.keys?.[low];
  if (action) {
    e.preventDefault();
    if (!e.repeat) void modal.run(action);
  } else if (low === 'z' && app.toasts.current?.undo) {
    e.preventDefault();
    app.toasts.current.undo();
  }
}

export function onKey(app: App, e: KeyboardEvent) {
  if (e.defaultPrevented) return;
  const meta = e.metaKey || e.ctrlKey;
  const top = app.top;
  const undo = app.toasts.current?.undo;

  if (e.key === 'Escape') {
    e.preventDefault();
    if (top?.kind === 'item' && typing(e.target)) document.getElementById('modal')?.focus();
    // Escape closes Settings from a subpage too; Back steps out of it.
    else if (top?.kind === 'settings' && app.mode !== 'phone') app.close(top);
    else app.handleBack();
    return;
  }
  if (e.key === 'Tab' && top) {
    // A toast inside the sheet would otherwise be listed twice.
    const list = [
      ...new Set([
        ...focusables(document.querySelector(`[data-layer="${top.id}"]`)),
        ...focusables(document.querySelector('.toasts')),
      ]),
    ];
    if (!list.length) return;
    e.preventDefault();
    return move(list, e.shiftKey ? -1 : 1);
  }
  if (meta && e.key.toLowerCase() === 'k') {
    e.preventDefault();
    app.closeMenu();
    return openFind(app, '');
  }
  if (meta && !e.shiftKey && e.key.toLowerCase() === 'z' && undo && !typing(e.target)) {
    e.preventDefault();
    return undo();
  }
  if (meta && e.key === ',') {
    e.preventDefault();
    if (!app.find('settings')) app.openSettings();
    return;
  }
  if (meta && /^[1-9]$/.test(e.key)) {
    const place = app.places[Number(e.key) - 1];
    if (place) {
      e.preventDefault();
      void app.go(place);
    }
    return;
  }
  if (top?.kind === 'menu' && (e.key === 'ArrowDown' || e.key === 'ArrowUp')) {
    e.preventDefault();
    const items = focusables(document.querySelector(`[data-layer="${top.id}"]`));
    return move(items, e.key === 'ArrowDown' ? 1 : -1);
  }
  if (top?.kind === 'item') return inModal(app, e);
  if (meta || e.altKey || top || typing(e.target)) return;
  onScreen(app, e);
}

function openFind(app: App, seed: string) {
  if (app.layers.length && !(app.layers.length === 1 && app.top?.kind === 'item')) return;
  const row = within(document.activeElement, '#col .item');
  const key = app.modal.key ?? row?.dataset.key;
  app.open({ kind: 'find', seed, target: key ? refOf(key) : null });
}

function onScreen(app: App, e: KeyboardEvent) {
  const k = e.key;
  const low = k.toLowerCase();
  if (k === 'Enter') {
    if (e.repeat || app.modal.guarded) e.preventDefault();
    return;
  }
  if (k === 'ArrowDown' || k === 'ArrowUp' || low === 'j' || low === 'k') {
    if (within(e.target, '[role="radiogroup"], [role="separator"]')) return;
    const rows = [...document.querySelectorAll<HTMLElement>('#col .item .hit, #col button.up')];
    if (!rows.length) return;
    e.preventDefault();
    const down = k === 'ArrowDown' || low === 'j';
    const current = within(e.target, '.item')?.querySelector<HTMLElement>('.hit') ?? e.target;
    const at = rows.indexOf(current as HTMLElement);
    const next =
      at < 0
        ? down
          ? 0
          : rows.length - 1
        : Math.max(0, Math.min(rows.length - 1, at + (down ? 1 : -1)));
    rows[next]?.focus();
    rows[next]?.scrollIntoView({ block: 'nearest' });
    return;
  }
  const act = (run: () => void) => {
    e.preventDefault();
    run();
  };
  if (k === '?') return act(() => app.open({ kind: 'shortcuts' }));
  if (k === '/') return act(() => openFind(app, ''));
  if (k === '[') {
    if (app.mac && app.mode !== 'phone') act(() => app.toggleSidebar());
    return;
  }
  const undo = app.toasts.current?.undo;
  if (low === 'z' && undo) return act(undo);
  if (low === 'n' && app.newItems.length) {
    return act(() => newMenu(app, document.getElementById('newbtn')));
  }
  const row = within(e.target, '#col .item');
  if (low === 'e' && row?.dataset.key) {
    const action = app.modal.view(row.dataset.key)?.keys?.e;
    if (action) act(() => void app.modal.run(action, row.dataset.key));
  }
}
