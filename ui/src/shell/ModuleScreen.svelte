<script lang="ts">
  import ItemRow from '../home/ItemRow.svelte';
  import { useApp } from './store.svelte';

  let { id }: { id: string } = $props();
  const app = useApp();

  const info = $derived(app.info(id));
  const failed = $derived(
    info?.status.state === 'failed' ? info.status.reason : (app.broken[id] ?? null),
  );
  const ui = $derived(app.ui(id));
  const retrying = $derived(app.retrying.includes(id));
  const view = $derived(
    ui && !failed ? ui.list(app.moduleData(id), app.filters[id] ?? '') : null,
  );
</script>

{#if failed}
  <div class="empty" role="alert">
    <h2>{app.nameOf(id)} is not working</h2>
    <p>{failed}</p>
    <div class="actions">
      <button type="button" class="btn primary" disabled={retrying || app.offline} onclick={() => app.retryModule(id)}>
        {#if retrying}<span class="spin" aria-hidden="true"></span>Retrying{:else}Retry{/if}
      </button>
      <button type="button" class="btn" onclick={() => app.openSettings(`module:${id}`)}>Open its settings</button>
    </div>
  </div>
{:else if view}
  {#if view.summary}
    {@const Summary = view.summary.component}
    <div class="budgetslot"><Summary {...view.summary.props} /></div>
  {/if}
  {#each view.sections as section (section.label)}
    <section aria-label={section.label}>
      {#if section.heading}<div class="sh"><h2>{section.heading}</h2></div>{/if}
      {#if section.rows.length}
        <div class="list">
          {#each section.rows as row (row.id)}
            <ItemRow {row} item={{ module: id, id: row.id }} list="all" />
          {/each}
        </div>
      {/if}
    </section>
  {/each}
  {#if view.sections.every((s) => !s.rows.length)}
    <div class="empty">
      <h2>{view.empty.title}</h2>
      <p>{view.empty.text}</p>
      {#if view.empty.action}
        {@const action = view.empty.action}
        <button type="button" class="btn" onclick={() => (app.filters[id] = action.filter)}>{action.label}</button>
      {/if}
    </div>
  {/if}
{:else}
  <div class="empty">
    <h2>{app.nameOf(id)}</h2>
    <p>This version of Talaria has no screen for this module.</p>
  </div>
{/if}
