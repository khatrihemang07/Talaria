<script lang="ts">
  import { useApp } from '../shell/store.svelte';
  import { SETTING } from '../shell/setting-names';
  import Row from './Row.svelte';

  const app = useApp();
  const help = $derived(
    `Talaria ${app.engine?.version ?? ''}${app.engine?.sandbox ? ', Sandbox with sample data' : ''}`,
  );
</script>

<div class="group">
  <Row name={SETTING.version} {help} quiet />
</div>
