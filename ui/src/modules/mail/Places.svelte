<!-- Mail's own places: the inbox, the folders and the plain lists. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import { acts, folderOf } from './adapter';
  import { folderIcon } from './folder-kit.svelte';
  import type { Screen } from './view.svelte';

  /** `chosen`: told once a place was gone to, to close what it stood in. */
  let { screen, chosen }: { screen: Screen; chosen?: () => void } = $props();
  const host = $derived(screen.host);
  const overview = $derived(screen.data.overview);
  const folders = $derived((overview?.folders ?? []).filter((f) => !f.hidden));
  const here = $derived(folderOf(screen.place));
  const LISTS = [
    ['starred', 'Starred', 'star'],
    ['unread', 'Unread', 'unread'],
    ['sent', 'Sent', 'send'],
    ['all', 'All mail', 'mail'],
  ] as const;

  let over = $state('');
  const DRAGGED = 'text/x-talaria-mail';
  function hover(event: DragEvent, id: string) {
    if (host.off || !event.dataTransfer?.types.includes(DRAGGED)) return;
    event.preventDefault();
    over = id;
  }
  function drop(event: DragEvent, id: string, sections: number) {
    over = '';
    const mail = event.dataTransfer?.getData(DRAGGED);
    if (!mail) return;
    event.preventDefault();
    // A folder with sections has to be told which.
    if (sections) screen.move([mail]);
    else void screen.change(acts.move([mail], id), [mail], true);
  }

  function go(place: string) {
    screen.go(place);
    chosen?.();
  }
  function jump(folder: string, section: string) {
    screen.unfolded[section] = true;
    go(`folder:${folder}`);
    requestAnimationFrame(() =>
      screen.list?.querySelector(`[data-section="${CSS.escape(section)}"]`)?.scrollIntoView?.({ block: 'start' }),
    );
  }
</script>

<nav class="f-side" aria-label="Mail places">
  <div class="f-title" data-tauri-drag-region="deep">
    <h1>Mail</h1>
    <button type="button" class="ibtn" aria-label="Write a mail" title="Write (C)" data-f="f-write" disabled={host.off} onclick={() => screen.write()}><Icon name="edit" /></button>
  </div>
  <button type="button" class="f-nav f-find" aria-current={screen.place === 'search' ? 'page' : undefined} onclick={() => go('search')}>
    <Icon name="search" /><span>Search</span><kbd aria-hidden="true">/</kbd>
  </button>
  <button type="button" class="f-nav" aria-current={screen.place === 'inbox' ? 'page' : undefined} onclick={() => go('inbox')}>
    <Icon name="inbox" /><span>Inbox</span>{#if overview?.needs}<em>{overview.needs}</em>{/if}
  </button>
  {#if folders.length}<div class="f-label">Folders</div>{/if}
  {#each folders as folder (folder.id)}
    <button
      type="button"
      class="f-nav"
      class:here={here === folder.id}
      class:is-over={over === folder.id}
      aria-current={here === folder.id ? 'page' : undefined}
      ondragover={(e) => hover(e, folder.id)}
      ondragleave={() => (over = '')}
      ondrop={(e) => drop(e, folder.id, folder.sections.length)}
      onclick={() => go(`folder:${folder.id}`)}
    >
      <Icon name={folderIcon(folder.icon)} /><span>{folder.name}</span>{#if folder.fresh}<em>{folder.fresh}<span class="sr"> new</span></em>{/if}
    </button>
    {#if here === folder.id && folder.sections.length > 1}
      <div class="f-subs">
        {#each folder.sections.filter((s) => s.count && !s.hidden) as section (section.id)}
          <button
            type="button"
            class="f-nav f-subnav"
            class:is-over={over === section.id}
            ondragover={(e) => hover(e, section.id)}
            ondragleave={() => (over = '')}
            ondrop={(e) => drop(e, section.id, 0)}
            onclick={() => jump(folder.id, section.id)}
          ><span>{section.name}</span><em>{section.count}</em></button>
        {/each}
      </div>
    {/if}
  {/each}
  {#if overview?.sorting.on}
    <button type="button" class="f-nav f-addnew" onclick={() => screen.manage(true)}><Icon name="plus" /><span>Add folder</span></button>
    {#if host.phone}
      <button type="button" class="f-nav f-addnew" onclick={() => screen.manage()}><Icon name="gear" /><span>Manage folders</span></button>
    {/if}
  {/if}
  <div class="f-rule"></div>
  {#each LISTS as [id, name, icon] (id)}
    <button type="button" class="f-nav" aria-current={screen.place === id ? 'page' : undefined} onclick={() => go(id)}>
      <Icon name={icon} /><span>{name}</span>
    </button>
  {/each}
</nav>
