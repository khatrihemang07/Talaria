<!-- What the user decides of an item: done, not doing it, or for a sign-in that it was not them. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import type { About } from './about';
  import type { Screen } from './view.svelte';

  let { screen, about, solid = true }: { screen: Screen; about: About; solid?: boolean } = $props();
  const host = $derived(screen.host);
</script>

{#if about.decide}
  {#if about.need}<button type="button" class="f-done" class:solid disabled={host.off} onclick={() => screen.done(about.id)}><Icon name="check" /><span>Done</span></button>{/if}
  {#if about.signin}
    <button type="button" class="f-verb" onclick={() => (screen.notMe = about.id)}>Not me</button>
  {:else}
    <button type="button" class="f-verb" disabled={host.off} onclick={() => (screen.dropping = about.id)}>Not doing it</button>
  {/if}
{/if}
{#if about.signin && screen.notMe === about.id}
  <p class="f-advice" role="status">Change your password at the service, then press Done. This stays on top until you do.</p>
{/if}
