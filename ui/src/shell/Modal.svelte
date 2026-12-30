<script lang="ts">
  import { tick, untrack } from 'svelte';
  import Icon from '../lib/design/Icon.svelte';
  import Tile from '../lib/design/Tile.svelte';
  import type { Action } from '../lib/modules/types';
  import { type Layer, useApp } from './store.svelte';
  import Dialog from './Dialog.svelte';
  import { refOf } from './modal-controller.svelte';
  import { calm } from './motion';
  import Toasts from './Toasts.svelte';
  import { PageTurner } from './turn.svelte';

  let { layer }: { layer: Layer } = $props();
  const app = useApp();
  const modal = app.modal;

  const view = $derived(modal.view());
  const queue = $derived(modal.queue);
  const module = $derived(modal.key ? refOf(modal.key).module : '');
  const locked = $derived(!!module && app.locked(module));
  const off = $derived(app.offline || locked);
  const why = $derived(
    locked
      ? `Update Talaria on ${app.updateLine('').includes('your Mac') ? 'your Mac' : `this ${app.noun}`} to change this.`
      : app.explains
        ? app.offlineReason
        : '',
  );
  const many = $derived((queue?.keys.length ?? 0) > 1);
  const hints = $derived(app.keyHints ? [...(view?.hints ?? []), ...(many ? ['J K move'] : [])] : []);
  const host = modal.host();
  const phone = $derived(app.mode === 'phone');
  const turner = new PageTurner(modal);

  let element = $state<HTMLElement>();
  let scroller = $state<HTMLElement>();
  /** Another item starts at its top, and a sheet settles to its height rather than jumping. */
  let shown = modal.key;
  let before = 0;
  $effect.pre(() => {
    void modal.key;
    before = element?.offsetHeight ?? 0;
  });
  $effect(() => {
    if (modal.key === shown) return;
    shown = modal.key;
    if (scroller) scroller.scrollTop = 0;
    const after = element?.offsetHeight ?? 0;
    if (!phone || !before || !after || Math.abs(after - before) < 2) return;
    if (calm()) return;
    element?.animate([{ height: `${before}px` }, { height: `${after}px` }], {
      duration: 220,
      easing: 'cubic-bezier(.25,.8,.25,1)',
    });
  });

  /** The main button, unless it is one the user has to go to. */
  const MAIN = '[data-main]:not([data-deliberate])';
  const style = (action: Action) => (action.style ? ` ${action.style}` : '');
  $effect(() => {
    const at = queue?.at ?? 0;
    const key = queue?.keys[at];
    if (key) app.reads.want(key, [queue?.keys[at - 1], queue?.keys[at + 1]]);
  });
  // A read can take away what had the focus: an answered question, or the button shown while the
  // item was being read. It stays in the dialog. Opened to do its main thing, it then goes to that
  // button, which may only now have arrived.
  $effect(() => {
    void view?.actions;
    void tick().then(() => {
      if (!element?.isConnected || element.inert) return;
      if (document.activeElement === document.body) element.focus({ preventScroll: true });
      if (modal.wantsMain && document.activeElement === element)
        element.querySelector<HTMLElement>(`[data-first], ${MAIN}`)?.focus({ preventScroll: true });
    });
  });

  /** Why something was refused is said beside its field where the body does that, and seen. */
  let beside = $state(false);
  $effect(() => {
    const problem = modal.problem;
    beside = false;
    if (!problem) return;
    void tick().then(() => {
      const why = element?.querySelector<HTMLElement>('[data-problem]');
      beside = !!why;
      const see = (e: Element | null | undefined) => e?.scrollIntoView({ block: 'nearest' });
      if (problem.field) see(document.getElementById(problem.field));
      see(why ?? element?.querySelector('.mc > .err'));
    });
  });
  // The item may go while it is open, as when its data is removed. Going through what waits
  // moves on from it instead.
  /** It was opened before its module had been read. */
  let waited = false;
  $effect(() => {
    const pending = !!module && app.pending(module);
    if (pending) {
      waited = true;
      return;
    }
    if (!waited) return;
    waited = false;
    untrack(() => {
      if (!view) return modal.missed(module);
      // Now that there is something to fill in, the caret goes where it would have.
      void tick().then(() => {
        if (element?.isConnected && document.activeElement === element)
          element.querySelector<HTMLElement>('[data-first]')?.focus({ preventScroll: true });
      });
    });
  });
  $effect(() => {
    if (queue && !view && !modal.busy && !modal.walking) modal.close();
  });
  $effect(() => {
    void [modal.key, app.home, app.data, modal.busy, modal.key && app.reads.get(modal.key)?.state];
    untrack(() => modal.sync());
  });
</script>

<Dialog {layer} kind="modal" id="modal" labelledby="m-title" initial={modal.wantsMain ? `[data-first], ${MAIN}` : '[data-first]'} pager={turner} bind:element>
  <header class="mh">
    <Tile icon={app.ui(module)?.icon ?? 'gear'} tint={app.ui(module)?.tint ?? 'grey'} />
    <b>{app.nameOf(module)}</b>
    <span class="pos" aria-live="polite">{many && queue ? `${queue.at + 1} of ${queue.keys.length}` : ''}</span>
    {#if many && queue}
      <!-- A phone turns pages by swiping; these stay for screen readers. -->
      <button type="button" class={phone ? 'sr' : 'ibtn'} tabindex={phone ? -1 : undefined} aria-label="Previous item" title="Previous (K)" disabled={queue.at <= 0} onclick={() => modal.step(-1)}>
        <Icon name="back" />
      </button>
      <button type="button" class={phone ? 'sr' : 'ibtn'} tabindex={phone ? -1 : undefined} aria-label="Next item" title="Next (J)" disabled={queue.at >= queue.keys.length - 1} onclick={() => modal.step(1)}>
        <Icon name="chevron" />
      </button>
    {/if}
    <button type="button" class="ibtn" aria-label="Close" title="Close (Esc)" onclick={() => modal.close()}>
      <Icon name="close" />
    </button>
  </header>
  {#if view}
    <div class="pages">
    <div class="track" bind:this={turner.track}>
    <div class="mbody" bind:this={scroller}>
      {#key modal.key}
        {@const Body = view.body.component}
        <div class="mc">
          <h2 id="m-title">{view.title}</h2>
          {#if view.meta}<p class="sub">{view.meta}</p>{/if}
          <Body {...view.body.props} {host} />
          {#if modal.problem && !beside}<div class="err" role="alert">{modal.problem.message}</div>{/if}
        </div>
      {/key}
    </div>
    {#each turner.beside as page (page.key)}
      {@const near = modal.view(page.key)}
      {#if near}
        {@const Near = near.body.component}
        <div class="mbody near" class:prev={page.by < 0} inert>
          <div class="mc">
            <h2>{near.title}</h2>
            {#if near.meta}<p class="sub">{near.meta}</p>{/if}
            <Near {...near.body.props} {host} />
          </div>
        </div>
      {/if}
    {/each}
    </div>
    </div>
    <!-- A sheet keeps its footer at the bottom; a dialog keeps it still and grows below it. -->
    {#if app.toastSheet === 'item' && app.mode === 'phone'}<Toasts inline />{/if}
    <footer class="mf">
      <!--
        By position: a label may change as the form is filled in. A deliberate action has its own
        button, so no button the user was on turns into it.
      -->
      {#each view.actions as action, i (action.deliberate ? action.label : i)}
        <button
          type="button"
          class="btn{style(action)}"
          data-main={action.main || undefined}
          data-deliberate={action.deliberate || undefined}
          disabled={(off || modal.busy) && !!action.act}
          onclick={() => modal.run(action)}
        >
          {modal.busy && action.main && action.doing ? action.doing : action.label}
        </button>
      {/each}
      {#if view.note || hints.length || why}
        <div class="info">
          {#if why}<div>{why}</div>{/if}
          {#if view.note}<div>{view.note}</div>{/if}
          {#if hints.length}<div class="hints">{#each hints as hint (hint)}<span>{hint}</span>{/each}</div>{/if}
        </div>
      {/if}
    </footer>
    {#if app.toastSheet === 'item' && app.mode !== 'phone'}<Toasts inline />{/if}
  {/if}
</Dialog>
