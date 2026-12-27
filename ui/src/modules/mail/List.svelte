<!-- The middle: the chosen place's header and what is in it. -->
<script lang="ts">
  import { tick } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import { SETTING } from '../../shell/setting-names';
  import { modulePane } from '../../shell/settings-index';
  import { useApp } from '../../shell/store.svelte';
  import { acts, folderOf } from './adapter';
  import FirstRun from './FirstRun.svelte';
  import Folder from './Folder.svelte';
  import { folderIcon } from './folder-kit.svelte';
  import Inbox from './Inbox.svelte';
  import Items from './Items.svelte';
  import Search from './Search.svelte';
  import { standing } from './states';
  import type { Screen } from './view.svelte';

  let { screen, beside }: { screen: Screen; beside: boolean } = $props();
  const app = useApp();
  const host = $derived(screen.host);
  const data = $derived(screen.data);
  const place = $derived(screen.place);
  const stands = $derived(standing(data, host.onEngine));
  const id = $derived(folderOf(place));
  const folder = $derived(data.overview?.folders.find((f) => f.id === id));
  const NAMES: Record<string, [string, 'inbox' | 'star' | 'unread' | 'send' | 'mail' | 'search']> = {
    inbox: ['Inbox', 'inbox'],
    starred: ['Starred', 'star'],
    unread: ['Unread', 'unread'],
    sent: ['Sent', 'send'],
    all: ['All mail', 'mail'],
    search: ['Search', 'search'],
    waiting: ['Still being read', 'inbox'],
    unsorted: ['Not sorted', 'inbox'],
    unsure: ['Not sure', 'inbox'],
  };
  const name = $derived(id ? (folder?.name ?? data.folder?.name ?? 'Folder') : NAMES[place]![0]);
  const icon = $derived(id ? folderIcon(folder?.icon ?? '') : NAMES[place]![1]);
  /** What is shown is not yet what was asked for. */
  const stale = $derived(data.place !== place);
  /** Why new mail is shown unread by AI, if it is. */
  const unread = $derived.by((): [string, string] | null => {
    const reading = data.overview?.reading;
    if (!reading || reading.state === 'on') return null;
    if (reading.state === 'waiting_for_gmail')
      return ['Checking your mail with Gmail.', 'New mail is sorted once that is done.'];
    if (reading.state === 'off') return ['Reading with AI is off.', 'New mail is shown without summaries or answers.'];
    const title = reading.state === 'no_connection' ? 'AI is off.' : 'AI is not reading new mail.';
    return [title, reading.reason];
  });
  const noAi = $derived(data.overview?.reading.state === 'no_connection');
  const setUp = () =>
    noAi ? app.openSettings('ai', SETTING.addConnection) : app.openSettings(modulePane('mail', 'reading'));
  /** Turned off, the inbox is a plain list; this asks for the first run again. */
  let again = $state(false);
  const firstRun = $derived(
    place === 'inbox' &&
      !!data.overview &&
      !data.overview.sorting.on &&
      (!data.overview.sorting.turnedOff || again) &&
      !stands.none &&
      !stands.unfetched &&
      !host.off,
  );
  const turnedOff = $derived(
    place === 'inbox' && !!data.overview?.sorting.turnedOff && !data.overview.sorting.on && !again && !stands.none,
  );
  const EMPTY: Record<string, [string, string]> = {
    starred: ['Nothing starred', 'Star a mail to keep it here.'],
    unread: ['Nothing unread', 'You have read everything.'],
    sent: ['Nothing in Sent', 'It will show here when there is something.'],
    all: ['No mail', 'Nothing has arrived or been sent in 30 days.'],
    waiting: ['Nothing is waiting', 'All that was still to be read now has its place.'],
    unsorted: ['Nothing is left unsorted', 'What was here now has its place.'],
    unsure: ['Nothing is unsure', 'All of it has its place.'],
  };

  function more(event: MouseEvent) {
    screen.menu(event.currentTarget as Element, [
      {
        label: 'Mark all read',
        run: () => {
          const ids = screen.order().filter((x) => screen.item(x)?.unread);
          if (ids.length) screen.markUnread(ids.slice(0, 200), false);
          else host.notify('Nothing is unread here.');
        },
      },
      { label: 'Check now', run: () => void host.act(acts.checkNow().name, null) },
      ...(data.overview?.sorting.on ? [{ label: 'Manage folders', run: () => screen.manage() }] : []),
      ...(host.phone ? [] : [{ label: 'Keys', run: () => app.open({ kind: 'shortcuts' }) }]),
      { label: 'Mail settings', run: () => app.openSettings(modulePane('mail')) },
    ]);
  }
  // Where the list was is where it is found again, once there are rows to scroll.
  let placed = false;
  $effect(() => {
    void [data, stale];
    if (placed || stale || !data.overview) return;
    placed = true;
    const top = screen.top;
    void tick().then(() => screen.list && top && (screen.list.scrollTop = top));
  });
  function scrolled() {
    screen.top = screen.list?.scrollTop ?? 0;
    screen.keep();
  }
  function connect() {
    host.openSettings('google');
  }
</script>

<div class="f-list" class:selecting={screen.selecting || screen.picked.length > 0} bind:this={screen.list} data-scroller inert={host.phone && !!screen.open} onscroll={scrolled}>
  {#if !firstRun}
    {#if host.phone}<h1 class="sr">Mail</h1>{/if}
    {#if host.phone && place !== 'search'}
      <div class="f-topbar">
        <div class="f-pill-search">
          <button type="button" class="ibtn" aria-label="Folders" onclick={() => screen.folders()}><Icon name="menu" /></button>
          <button type="button" class="f-searchgo" aria-label="Search" onclick={() => screen.go('search')}><span>Search mail</span></button>
        </div>
        <button type="button" class="ibtn f-write" aria-label="Write a mail" title={host.offReason || undefined} disabled={host.off} onclick={() => screen.write()}><Icon name="edit" /></button>
      </div>
    {/if}
    {#if host.phone}
      {#if place !== 'search'}
        <div class="f-titlerow">
          <div><h2>{name}</h2>{#if folder?.line}<p>{folder.line}</p>{/if}</div>
          <button type="button" class="ibtn" aria-label="More" onclick={more}><Icon name="more" /></button>
        </div>
      {/if}
    {:else}
      <header class="f-lhead" data-tauri-drag-region="deep">
        <span class="f-hicon"><Icon name={icon} /></span>
        <h2>{name}</h2>
        <span class="f-digest">{id && id !== 'banking' && id !== 'shopping' ? (folder?.line ?? '') : ''}</span>
        <button type="button" class="ibtn" aria-label={screen.selecting ? 'Stop selecting' : 'Select'} title={screen.selecting ? 'Stop selecting' : 'Select'} aria-pressed={screen.selecting} onclick={() => { screen.selecting = !screen.selecting; if (!screen.selecting) screen.picked = []; }}><Icon name="check" /></button>
        {#if beside}
          <button type="button" class="ibtn" aria-label={screen.hidden ? 'Show the summary' : 'Hide the summary'} title={screen.hidden ? 'Show the summary' : 'Hide the summary'} onclick={() => (screen.hidden = !screen.hidden)}><Icon name="panel" /></button>
        {/if}
        <button type="button" class="ibtn" aria-label="More" title="More" onclick={more}><Icon name="more" /></button>
      </header>
    {/if}
  {/if}
  {#if unread && !firstRun && !stands.none && !(host.phone && place === 'search')}
    <div class="f-noai" role="status">
      <Icon name="sparkle" />
      <span><b>{unread[0]}</b> {unread[1]}</span>
      {#if host.onEngine}<button type="button" class="f-quiet" onclick={setUp}>{noAi ? 'Set up AI' : 'Settings'}</button>{/if}
    </div>
  {/if}
  {#if turnedOff}
    <p class="quiet">Sorting is off. {#if !host.off}<button type="button" class="link" onclick={() => (again = true)}>See how it would sort</button>{/if}</p>
  {/if}
  <div class="f-body">
    {#if stands.none}
      <div class="empty">
        <h2>{stands.empty.title}</h2>
        <p>{stands.empty.text}</p>
        {#if stands.empty.action}<button type="button" class="btn" onclick={connect}>{stands.empty.action.label}</button>{/if}
      </div>
    {:else if firstRun}
      <FirstRun {host} />
    {:else if stands.unfetched && !data.inbox?.needs.length && !data.inbox?.unsure.length}
      <div class="empty"><h2>{stands.empty.title}</h2><p>{stands.empty.text}</p></div>
    {:else if place === 'search'}
      <Search {screen} />
    {:else if stale || !data.overview}
      <p class="quiet" role="status">{host.off ? 'That is not in the saved copy.' : 'Reading your mail'}</p>
    {:else if id}
      <Folder {screen} />
    {:else if place === 'inbox'}
      <Inbox {screen} />
    {:else if data.items.length}
      <div class="f-group"><Items {screen} items={data.items} /></div>
      {#if data.next}<div class="f-end"><button type="button" class="f-quiet" disabled={host.off} onclick={() => host.showMore()}>Show more</button></div>{/if}
    {:else}
      <div class="empty"><h2>{EMPTY[place]?.[0]}</h2><p>{EMPTY[place]?.[1]}</p></div>
    {/if}
  </div>
</div>
