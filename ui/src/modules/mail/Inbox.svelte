<!-- The inbox: what needs the user, what nobody could place, and one row a folder. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import { folderIcon } from './folder-kit.svelte';
  import Items from './Items.svelte';
  import Senders from './Senders.svelte';
  import type { Screen } from './view.svelte';

  let { screen }: { screen: Screen } = $props();
  const inbox = $derived(screen.data.inbox);
  const sorted = $derived(!!screen.data.overview?.sorting.on);
  const folders = $derived((screen.data.overview?.folders ?? []).filter((f) => !f.hidden && f.count));
  const phone = $derived(screen.host.phone);

  function press(event: MouseEvent, id: string) {
    const key = `group:${id}`;
    if (event.detail > 0 && !phone && screen.selected !== key && (event.target as Element).matches('.f-what'))
      return screen.select(key);
    screen.go(`folder:${id}`);
  }
</script>

{#if inbox}
  {#if inbox.needs.length}
    <section aria-label="To do">
      <div class="f-h"><h3>To do</h3><span class="f-num">{inbox.needs.length}</span><i></i></div>
      <Items {screen} items={inbox.needs} form="todo" />
    </section>
  {/if}
  {#if inbox.unsure.length}
    <section aria-label={sorted ? 'Not sure where this goes' : 'Inbox'}>
      {#if sorted}<div class="f-h"><h3>Not sure where this goes</h3><i></i></div>{/if}
      <Items {screen} items={inbox.unsure} form={sorted ? 'todo' : 'line'} />
      {#if inbox.more}<div class="f-end"><button type="button" class="f-quiet" onclick={() => screen.go('all')}>{inbox.more} more in All mail</button></div>{/if}
    </section>
  {/if}
  {#if sorted && inbox.waiting}
    <!-- Not read by AI yet: nothing to press, only what is on its way into the folders. -->
    <section aria-label="Still being read">
      <div class="f-h"><h3>Still being read, {inbox.waiting.toLocaleString('en-US')} to go</h3><i></i></div>
      {#each inbox.unreadYet.slice(0, 5) as item (item.id)}
        <div class="f-row f-waits"><span class="f-who">{item.who}</span><span class="f-det">{item.headline}</span></div>
      {/each}
    </section>
  {/if}
  {#if folders.length}
    <section aria-label="Folders">
      <div class="f-h"><h3>Folders</h3><i></i></div>
      {#each folders as folder (folder.id)}
        <div class="f-row bundle" class:unread={folder.fresh} class:is-sel={screen.selected === `group:${folder.id}`}>
          {#if folder.fresh}<i class="f-dot" aria-hidden="true"></i>{/if}
          <span class="f-pick"><span class="f-tile"><Icon name={folderIcon(folder.icon)} /></span></span>
          <button type="button" class="f-hit" data-item="group:{folder.id}" onclick={(e) => press(e, folder.id)}>
            <span class="f-who">{folder.name} <span class="f-num">{folder.count}</span></span>
            <span class="f-what">
              {#if folder.senders.length}<Senders senders={folder.senders} host={screen.host} most={phone ? 3 : 4} people={folder.id === 'people'} />{/if}
              <span class="f-sdet">{folder.line}</span>
            </span>
          </button>
        </div>
      {/each}
    </section>
  {/if}
  {#if !inbox.needs.length && !inbox.unsure.length && !folders.length && !inbox.waiting}
    <div class="empty"><h2>Your inbox is empty</h2><p>New mail appears here.</p></div>
  {:else}
    <div class="f-end"><button type="button" class="f-quiet" onclick={() => screen.go('all')}>Older mail is in All mail</button></div>
  {/if}
{/if}
