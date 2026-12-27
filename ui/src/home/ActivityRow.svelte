<script lang="ts">
  import { tick } from 'svelte';
  import type { ActivityEntry } from '../lib/client/bindings';
  import Tile from '../lib/design/Tile.svelte';
  import { useApp } from '../shell/store.svelte';
  import { entryLine } from './activity';
  import ItemRow from './ItemRow.svelte';

  let { entry: a, when }: { entry: ActivityEntry; when: string } = $props();
  const app = useApp();
  let element = $state<HTMLElement>();
  const ui = $derived(a.module ? app.ui(a.module) : undefined);
  const tile = $derived({ icon: ui?.icon ?? ('gear' as const), tint: ui?.tint ?? ('grey' as const) });

  async function undo() {
    if (!a.undo || !(await app.undoToken(a.undo))) return;
    // The page reads itself again; wait for that, so the button has gone before focus is placed.
    if (app.screen === 'activity') await app.activity.load();
    await tick();
    // The button has gone with what it undid.
    if (document.activeElement === document.body) {
      element?.querySelector<HTMLElement>('.hit')?.focus({ preventScroll: true });
    }
  }
</script>

<div class="activity" data-entry={a.id} bind:this={element}>
  {#if a.item}
    <ItemRow row={{ id: a.item.id, title: a.title, sub: entryLine(a), meta: when }} item={a.item} list="activity" {tile} />
  {:else}
    <div class="item grow">
      <div class="row still">
        <span class="lead">{#if a.module}<Tile {...tile} />{/if}</span>
        <div class="hit" tabindex="-1">
          <span class="txt"><span class="ti">{a.title}</span><span class="sub">{entryLine(a)}</span></span>
          <span class="meta">{when}</span>
        </div>
      </div>
    </div>
  {/if}
  <!-- A module that is off could only refuse. -->
  {#if a.undo && !a.undoneAt && (!a.module || app.isOn(a.module))}
    <button type="button" class="btn plain" disabled={app.offline || (!!a.module && app.locked(a.module))} aria-label="Undo: {a.title}, {a.detail}" onclick={undo}>Undo</button>
  {/if}
</div>
