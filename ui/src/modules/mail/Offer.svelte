<!-- What was just said against a company: its mail can be left out of what needs the user. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import type { Screen } from './view.svelte';

  let { screen }: { screen: Screen } = $props();
</script>

{#if screen.offer}
  {@const company = screen.offer}
  <div class="offer">
    <button type="button" class="f-verb" disabled={screen.host.off} onclick={() => screen.ignore(company)}>Ignore {company}</button>
    <button type="button" class="ibtn" aria-label="Not now" onclick={() => (screen.offer = null)}><Icon name="close" /></button>
  </div>
{/if}

<style>
  .offer {
    display: flex;
    flex: none;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 8px 14px;
    border-bottom: 1px solid var(--line);
  }
</style>
