<script lang="ts">
  import Switch from '../lib/design/Switch.svelte';
  import type { CoreSettings } from '../lib/client/bindings';
  import { useApp } from '../shell/store.svelte';
  import Row from './Row.svelte';
  import { useSaved } from './saved.svelte';

  const app = useApp();
  const saved = useSaved();
  async function set(name: string, patch: Partial<CoreSettings>) {
    if (await app.set(patch)) saved.flash(name);
  }
</script>

<div class="group">
  <Row name="Menu bar icon" help="Keep Talaria in the menu bar">
    {#snippet control()}
      <Switch label="Menu bar icon" checked={app.settings.menuBarIcon} onchange={(v) => set('Menu bar icon', { menuBarIcon: v })} />
    {/snippet}
  </Row>
  <Row name="Open at login">
    {#snippet control()}
      <Switch label="Open at login" checked={app.settings.openAtLogin} onchange={(v) => set('Open at login', { openAtLogin: v })} />
    {/snippet}
  </Row>
</div>
