<!--
  Mail's screen before it has been read: its header and search where they will be, so that nothing
  moves when the mail comes.
-->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import type { ScreenHost } from '../../lib/modules/types';

  let { host, children }: { host: ScreenHost; children: Snippet } = $props();
  const place = $derived((host.view() as { place?: string } | undefined)?.place ?? 'inbox');
  const name = $derived(place === 'inbox' ? 'Inbox' : 'Mail');
</script>

<div class="fmail" class:phone={host.phone}>
  {#if !host.phone}
    <nav class="f-side" aria-label="Mail places">
      <div class="f-title" data-tauri-drag-region="deep">
        <h1>Mail</h1>
        <button type="button" class="ibtn" aria-label="Write a mail" disabled><Icon name="edit" /></button>
      </div>
      <button type="button" class="f-nav f-find" disabled><Icon name="search" /><span>Search</span></button>
    </nav>
  {/if}
  <div class="f-main">
    <div class="f-list">
      {#if host.phone}
        <h1 class="sr">Mail</h1>
        <div class="f-topbar">
          <div class="f-pill-search">
            <button type="button" class="ibtn" aria-label="Folders" disabled><Icon name="menu" /></button>
            <button type="button" class="f-searchgo" aria-label="Search" disabled><span>Search mail</span></button>
          </div>
          <button type="button" class="ibtn f-write" aria-label="Write a mail" disabled><Icon name="edit" /></button>
        </div>
        <div class="f-titlerow"><div><h2>{name}</h2></div></div>
      {:else}
        <header class="f-lhead" data-tauri-drag-region="deep">
          <span class="f-hicon"><Icon name="inbox" /></span>
          <h2>{name}</h2>
        </header>
      {/if}
      <div class="f-body">{@render children()}</div>
    </div>
  </div>
</div>
