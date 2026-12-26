<script lang="ts">
  import { useApp } from '../shell/store.svelte';
  import { removeRow, SETTING } from '../shell/setting-names';
  import Row from './Row.svelte';

  const app = useApp();

</script>

<div class="group">
  <Row name={SETTING.dataFolder} help={app.engine?.dataFolder} quiet />
</div>
<div class="group">
  <h3>Module data</h3>
  {#each app.modules as m (m.id)}
    <Row name={removeRow(m.name)} help="Deletes what this module holds on the engine" quiet>
      {#snippet control()}
        <button type="button" class="btn danger" aria-label="Remove {m.name} data" disabled={app.offline || app.locked(m.id)} onclick={() => app.removeData(m.id)}>Remove</button>
      {/snippet}
    </Row>
  {:else}
    <p class="quiet">No modules are installed yet, so there is no module data.</p>
  {/each}
</div>
