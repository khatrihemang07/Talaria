<script lang="ts">
  import Switch from '../lib/design/Switch.svelte';
  import KeyRows from '../shell/KeyRows.svelte';
  import { SETTING } from '../shell/setting-names';
  import { macOptions, touchOnly } from '../shell/settings-index';
  import { useApp } from '../shell/store.svelte';
  import Row from './Row.svelte';
  import { useSettingSaver } from './saved.svelte';

  const app = useApp();
  const set = useSettingSaver();
  const version = $derived(
    `Talaria ${app.engine?.version ?? __VERSION__}${app.engine?.sandbox ? ', Sandbox with sample data' : ''}`,
  );
</script>

{#if macOptions(app)}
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
{/if}
<div class="group">
  <Row name={SETTING.version} help={version} quiet />
</div>
{#if !touchOnly(app)}
  <div class="group" data-set={SETTING.shortcuts}>
    <h3>{SETTING.shortcuts}</h3>
    <KeyRows />
  </div>
{/if}
