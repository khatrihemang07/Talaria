<!-- A row that opens a subpage, saying what is in it and anything there that needs attention. -->
<script lang="ts">
  import Icon from '../lib/design/Icon.svelte';
  import { useApp } from '../shell/store.svelte';

  let { to, name, summary }: { to: string; name: string; summary: string } = $props();
  const app = useApp();
</script>

<button type="button" class="set fact" data-sub={to} aria-label="{name}, {summary}" onclick={() => (app.settingsPane = to)}>
  <span class="l">
    <b>{name}</b>
    <small>{summary}</small>
  </span>
  <span class="chev"><Icon name="chevron" /></span>
</button>
