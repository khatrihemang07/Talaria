<script lang="ts">
  import { useApp } from '../shell/store.svelte';
  import Row from './Row.svelte';

  const app = useApp();

  function remove(id: string, name: string) {
    app.confirm(
      `Remove ${name} data?`,
      `Everything Talaria holds for ${name} will be deleted from the engine.`,
      'Remove data',
      () =>
        void app.attempt(async () => {
          const outcome = await app.client.call('module_data_remove', { id });
          await app.refresh();
          const undo = outcome.undo;
          app.toasts.show(outcome.message, undo ? () => void app.undoToken(undo) : undefined);
        }),
    );
  }
</script>

<div class="group">
  <Row name="Data folder" help={app.engine?.dataFolder} quiet />
</div>
<div class="group">
  <h3>Module data</h3>
  {#each app.modules as m (m.id)}
    <Row name="Remove {m.name} data" help="Deletes what this module holds on the engine" quiet>
      {#snippet control()}
        <button type="button" class="btn danger" aria-label="Remove {m.name} data" disabled={app.offline} onclick={() => remove(m.id, m.name)}>Remove</button>
      {/snippet}
    </Row>
  {:else}
    <p class="quiet">No modules are installed yet, so there is no module data.</p>
  {/each}
</div>
