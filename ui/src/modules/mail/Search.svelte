<!-- The search field and what it finds, among what is held and what was kept of older mail. -->
<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import Items from './Items.svelte';
  import type { Screen } from './view.svelte';

  let { screen }: { screen: Screen } = $props();
  let field = $state<HTMLInputElement>();
  let text = $state(untrack(() => screen.view.q ?? ''));
  let timer: ReturnType<typeof setTimeout> | undefined;
  const found = $derived(screen.data.found);
  const current = $derived(screen.data.place === 'search' && screen.data.q === text.trim());

  // Asked once the typing rests: each asking reads everything again.
  function typed() {
    clearTimeout(timer);
    timer = setTimeout(() => screen.go('search', text), 200);
  }
  onMount(() => {
    field?.focus({ preventScroll: true });
    return () => clearTimeout(timer);
  });
</script>

<div class="f-search" role="search">
  {#if screen.host.phone}
    <button type="button" class="ibtn" aria-label="Back to the inbox" onclick={() => screen.go('inbox')}><Icon name="back" /></button>
  {/if}
  <label class="f-field">
    <Icon name="search" />
    <input bind:this={field} bind:value={text} oninput={typed} class="f-input" type="search" data-search aria-label="Search mail" placeholder="Search mail and what you said" autocomplete="off" enterkeyhint="search" />
  </label>
</div>
{#if text.trim()}
  {#if !current}
    <div class="f-end" role="status">{screen.host.offReason ? 'That is not in the saved copy.' : 'Searching'}</div>
  {:else if found?.items.length}
    <section aria-label="Found">
      <div class="f-h"><h3>Found</h3><span class="f-num">{found.items.length + found.more}</span><i></i></div>
      <Items {screen} items={found.items} />
      {#if found.more}<div class="f-end">{found.more} more. Add a word to narrow it.</div>{/if}
    </section>
  {:else}
    <div class="f-end" role="status">Nothing found. Try fewer words.</div>
  {/if}
{/if}
