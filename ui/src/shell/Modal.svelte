<script lang="ts">
  import Icon from '../lib/design/Icon.svelte';
  import Tile from '../lib/design/Tile.svelte';
  import type { Action } from '../lib/modules/types';
  import { type Layer, useApp } from './store.svelte';
  import Dialog from './Dialog.svelte';
  import { refOf } from './modal-controller.svelte';
  import { swipeDown } from './swipe';
  import Toasts from './Toasts.svelte';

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
      : app.offline
        ? app.offlineReason
        : '',
  );
  const many = $derived((queue?.keys.length ?? 0) > 1);
  const hints = $derived(app.keyHints ? [...(view?.hints ?? []), ...(many ? ['J K move'] : [])] : []);
  const host = modal.host();
  const swipe = { enabled: () => app.mode === 'phone', close: () => modal.close() };

  const style = (action: Action) => (action.style ? ` ${action.style}` : '');
  // The item may go while it is open, as when its data is removed.
  $effect(() => {
    if (queue && !view && !modal.busy) modal.close();
  });
</script>

<Dialog {layer} kind="modal" id="modal" labelledby="m-title" initial={modal.wantsMain ? '[data-first], [data-main]' : '[data-first]'}>
  <div class="grab" aria-hidden="true" use:swipeDown={swipe}></div>
  <header class="mh" use:swipeDown={swipe}>
    <Tile icon={app.ui(module)?.icon ?? 'gear'} tint={app.ui(module)?.tint ?? 'grey'} />
    <b>{app.nameOf(module)}</b>
    <span class="pos" aria-live="polite">{many && queue ? `${queue.at + 1} of ${queue.keys.length}` : ''}</span>
    {#if many && queue}
      <button type="button" class="ibtn" aria-label="Previous item" title="Previous (K)" disabled={queue.at <= 0} onclick={() => modal.step(-1)}>
        <Icon name="back" />
      </button>
      <button type="button" class="ibtn" aria-label="Next item" title="Next (J)" disabled={queue.at >= queue.keys.length - 1} onclick={() => modal.step(1)}>
        <Icon name="chevron" />
      </button>
    {/if}
    <button type="button" class="ibtn" aria-label="Close" title="Close (Esc)" onclick={() => modal.close()}>
      <Icon name="close" />
    </button>
  </header>
  {#if view}
    <div class="mbody">
      {#key modal.key}
        {@const Body = view.body.component}
        <div class="mc">
          <h2 id="m-title">{view.title}</h2>
          {#if view.meta}<p class="sub">{view.meta}</p>{/if}
          <Body {...view.body.props} {host} />
          {#if modal.problem}<div class="err" role="alert">{modal.problem.message}</div>{/if}
        </div>
      {/key}
    </div>
    {#if app.toastSheet === 'item'}<Toasts inline />{/if}
    <footer class="mf">
      <!-- By position: a label may change as the form is filled in. -->
      {#each view.actions as action, i (i)}
        <button
          type="button"
          class="btn{style(action)}"
          data-main={action.main || undefined}
          disabled={(off || modal.busy) && !!action.act}
          onclick={() => modal.run(action)}
        >
          {action.label}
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
  {/if}
</Dialog>
