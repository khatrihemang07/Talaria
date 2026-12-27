<!-- The mails that would move, each with a tick. -->
<script lang="ts">
  import { mails } from './folder-kit.svelte';
  import type { MailItem } from './types';

  let { items, left = $bindable() }: { items: MailItem[]; left: Record<string, boolean> } = $props();
  const chosen = $derived(items.filter((m) => !left[m.id]).length);
</script>

<div class="mf-preview">
  <b role="status">{mails(chosen)} would move</b>
  <ul>
    {#each items as m (m.id)}
      <li>
        <label>
          <input type="checkbox" checked={!left[m.id]} onchange={(e) => (left = { ...left, [m.id]: !e.currentTarget.checked })} />
          <span><b>{m.who}</b><small>{m.headline}</small></span>
        </label>
      </li>
    {/each}
  </ul>
</div>
