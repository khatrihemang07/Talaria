<script lang="ts">
  import Switch from '../lib/design/Switch.svelte';
  import { useApp } from '../shell/store.svelte';
  import { SETTING } from '../shell/setting-names';
  import Row from './Row.svelte';
  import { useSettingSaver } from './saved.svelte';

  const app = useApp();
  const set = useSettingSaver();
</script>

<div class="group">
  {#if app.isCompanion}<h3>{app.engineName}</h3>{/if}
  <Row name={SETTING.menuBar} help="Keep Talaria in the menu bar">
    {#snippet control()}
      <Switch label="Menu bar icon" checked={app.settings.menuBarIcon} disabled={app.offline} onchange={(v) => set(SETTING.menuBar, { menuBarIcon: v })} />
    {/snippet}
  </Row>
  <Row name={SETTING.login}>
    {#snippet control()}
      <Switch label="Open at login" checked={app.settings.openAtLogin} disabled={app.offline} onchange={(v) => set(SETTING.login, { openAtLogin: v })} />
    {/snippet}
  </Row>
</div>
