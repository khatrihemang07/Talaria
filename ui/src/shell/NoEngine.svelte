<script lang="ts">
  import { useApp } from './store.svelte';

  const app = useApp();
  const device = $derived(app.engine?.platform === 'android' ? 'phone' : 'device');
</script>

<div class="empty">
  <h2>This {device} has no engine</h2>
  <p>
    Talaria’s engine runs on a Mac, which holds your data and does the work. Connecting this {device}
    to it is not available yet.
  </p>
</div>
