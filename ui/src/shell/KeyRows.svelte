<script lang="ts">
  import { shortcuts } from './shortcuts';
  import { useApp } from './store.svelte';

  const app = useApp();
</script>

{#each shortcuts(app) as [what, keys] (what)}
  <div class="keys"><span>{what}</span><span class="kbd">{keys}</span></div>
{/each}
