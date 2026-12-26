<script lang="ts">
  import Icon from '../lib/design/Icon.svelte';
  import Tile from '../lib/design/Tile.svelte';
  import type { ItemRef } from '../lib/client/bindings';
  import type { Row, Tint } from '../lib/modules/types';
  import type { IconName } from '../lib/design/icons';
  import { useApp } from '../shell/store.svelte';
  import type { ListName } from '../shell/queue';
  import { keyOf } from '../shell/modal-controller.svelte';

  let {
    row,
    item,
    list,
    tile = undefined,
    action = undefined,
  }: {
    row: Row;
    item: ItemRef;
    list: ListName;
    tile?: { icon: IconName; tint: Tint };
    action?: { text: string; label: string; primary: boolean; run: () => void };
  } = $props();

  const app = useApp();
  const open = () => app.modal.open(item, { list });
</script>

<div class="item" class:unread={row.unread} data-key={keyOf(item)} data-list={list}>
  <!-- The button inside is the control; clicking elsewhere on the row is a pointer shortcut. -->
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="row" onclick={open}>
    <span class="lead">
      {#if tile}<Tile {...tile} />{:else if row.dot}<span class="dot" aria-hidden="true"></span>{/if}
    </span>
    <button type="button" class="hit">
      {#if row.unread}<span class="sr">Unread. </span>{/if}
      <span class="txt"><span class="ti" class:oneline={row.snippet !== undefined}>{row.title}</span>{#if row.snippet}<span class="sub oneline"><span class="subj">{row.sub}</span><span class="snip">{row.snippet}</span></span>{:else}<span class="sub">{row.sub}</span>{/if}</span>
      {#if row.flag}<span class="flag">{row.flag}</span>{/if}
      {#if row.files}<span class="meta mark"><Icon name="clip" /><span class="sr">Has files.</span></span>{/if}
      {#if row.extra}<span class="meta">{row.extra}</span>{/if}
      {#if row.meta}<span class="meta" class:amt={row.amount}>{row.meta}</span>{/if}
    </button>
    {#if action}
      <button
        type="button"
        class="btn act"
        class:primary={action.primary}
        aria-label={action.label}
        disabled={app.offline || app.locked(item.module)}
        onclick={(e) => {
          e.stopPropagation();
          action.run();
        }}
      >
        {action.text}
      </button>
    {/if}
  </div>
</div>
