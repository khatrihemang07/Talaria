<script lang="ts">
  import { useApp } from '../shell/store.svelte';
  import { SETTING } from '../shell/setting-names';
  import Row from './Row.svelte';

  const app = useApp();
  const status = $derived.by(() => {
    const s = app.engine?.status;
    if (app.offline) return 'Not answering.';
    if (s?.state === 'missing') {
      return `Not ready. Needs ${s.prerequisites.filter((p) => !p.met).map((p) => p.label).join(', ')}.`;
    }
    return 'Ready.';
  });
</script>

<div class="group">
  <Row name={SETTING.engine} help="{app.engine?.deviceName} holds your data and does the work. {status}" quiet />
  <Row name={SETTING.version} help={app.engine?.version} quiet />
  <Row name={SETTING.dataFolder} help={app.engine?.dataFolder} quiet />
</div>
