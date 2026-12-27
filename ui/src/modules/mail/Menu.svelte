<!-- A short menu under the button that asked for it. -->
<script lang="ts">
  import type { PanelHost } from '../../lib/modules/types';

  let { entries, host }: { entries: { label: string; run: () => void }[]; host: PanelHost } = $props();
</script>

<div role="menu" aria-label="Actions">
  {#each entries as entry, i (entry.label)}
    <button
      type="button"
      class="nav"
      role="menuitem"
      data-first={i === 0 || undefined}
      onclick={() => {
        host.close();
        entry.run();
      }}
    >
      <span class="lbl">{entry.label}</span>
    </button>
  {/each}
</div>
