<script lang="ts">
  import Icon from '../lib/design/Icon.svelte';
  import Tile from '../lib/design/Tile.svelte';
  import { useApp } from '../shell/store.svelte';
  import FigureBody from './FigureBody.svelte';
  import FigureEditor from './FigureEditor.svelte';

  let { across = false }: { across?: boolean } = $props();
  const app = useApp();
  const editing = $derived(app.editingFigures);
  const figureOf = (id: string) => app.home?.figures.find((f) => f.module === id)?.figure;
</script>

<div class="panel" class:across class:editing role="complementary" aria-label="Figures">
  <div class="phead">
    <button type="button" class="ibtn" data-f="editfigs" disabled={app.offline} aria-label={editing ? 'Done editing figures' : 'Edit figures'} onclick={() => (app.editingFigures = !editing)}>
      {editing ? 'Done' : 'Edit'}
    </button>
    <button type="button" class="ibtn" data-f="hidefigs" disabled={app.offline} aria-label="Hide figures" title="Hide figures" onclick={() => app.setFiguresCollapsed(true)}>
      <Icon name="panel" />
    </button>
  </div>
  {#if editing}
    <div><FigureEditor /></div>
  {:else}
    {#each app.shownFigureIds as id (id)}
      {@const figure = figureOf(id)}
      {#if figure}
        <div class="fg">
          <h2>
            <button type="button" class="fh" aria-label="{app.nameOf(id)}, show all" onclick={() => app.go(id)}>
              <Tile icon={app.ui(id)?.icon ?? 'gear'} tint={app.ui(id)?.tint ?? 'grey'} />
              <span>{app.nameOf(id)}</span>
              <Icon name="chevron" />
            </button>
          </h2>
          <FigureBody module={id} {figure} />
        </div>
      {/if}
    {:else}
      <p class="sub">All figures are hidden. Edit to bring them back.</p>
    {/each}
  {/if}
</div>
