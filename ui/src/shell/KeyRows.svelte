<script lang="ts">
  import { SHORTCUTS } from './keyboard-list';
</script>

{#each SHORTCUTS as [what, keys] (what)}
  <div class="keys"><span>{what}</span><span class="kbd">{keys}</span></div>
{/each}
