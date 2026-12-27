<!-- The inbox: what needs the user, what nobody could place, and one row a folder. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import type { Item } from './adapter';
  import { folderIcon } from './folder-kit.svelte';
  import Items from './Items.svelte';
  import Senders from './Senders.svelte';
  import type { Screen } from './view.svelte';

  let { screen }: { screen: Screen } = $props();
  const inbox = $derived(screen.data.inbox);
  const sorted = $derived(!!screen.data.overview?.sorting.on);
  const folders = $derived((screen.data.overview?.folders ?? []).filter((f) => !f.hidden && f.count));
  const phone = $derived(screen.host.phone);
  const count = (n: number) => n.toLocaleString('en-US');
  /** With sorting off, what needs the user and then all the rest. */
  const plain = $derived(
    screen.data.items.filter((i) => !inbox?.needs.some((n) => n.id === i.id)),
  );
  /** What lies in folders that are hidden, which have no row of their own. */
  const hidden = $derived.by(() => {
    const places = (screen.data.overview?.folders ?? []).flatMap((f) => {
      if (f.hidden) return f.count ? [{ id: f.id, name: f.name, section: '', count: f.count }] : [];
      return f.sections
        .filter((s) => s.hidden && s.count)
        .map((s) => ({ id: f.id, name: `${f.name}, ${s.name}`, section: s.id, count: s.count }));
    });
    return inbox?.hidden ? places : [];
  });
  const inHidden = $derived(hidden.reduce((n, p) => n + p.count, 0));
  function go(place: (typeof hidden)[number]) {
    if (place.section) screen.unfolded[place.section] = true;
    screen.go(`folder:${place.id}`);
  }
  function toHidden(event: MouseEvent) {
    if (hidden.length === 1) return go(hidden[0]!);
    screen.menu(
      event.currentTarget as Element,
      hidden.map((p) => ({ label: p.name, run: () => go(p) })),
    );
  }
  const empty = $derived(
    !!inbox &&
      !inbox.needs.length &&
      !inbox.unsure.length &&
      !inbox.more &&
      !inbox.waiting &&
      !inbox.unsorted &&
      !inHidden &&
      !folders.length &&
      (sorted || !plain.length),
  );

  function press(event: MouseEvent, id: string) {
    const key = `group:${id}`;
    if (event.detail > 0 && !phone && screen.selected !== key && (event.target as Element).matches('.f-what'))
      return screen.select(key);
    screen.go(`folder:${id}`);
  }
</script>

{#snippet quiet(place: string, label: string, title: string, n: number, newest: Item[])}
  {#if n}
    <!-- Lies in no folder yet: its newest, and the way to all of it. -->
    <section aria-label={label}>
      <div class="f-h"><h3>{title}</h3><i></i></div>
      {#each newest.slice(0, 5) as item (item.id)}
        <div class="f-row f-waits"><span class="f-who">{item.who}</span><span class="f-det">{item.headline}</span></div>
      {/each}
      <div class="f-end"><button type="button" class="f-quiet" onclick={() => screen.go(place)}>Show all {count(n)}</button></div>
    </section>
  {/if}
{/snippet}

{#if inbox}
  {#if inbox.needs.length}
    <section aria-label="To do">
      <div class="f-h"><h3>To do</h3><span class="f-num">{inbox.needs.length}</span><i></i></div>
      <Items {screen} items={inbox.needs} form="todo" />
    </section>
  {/if}
  {#if !sorted}
    {#if plain.length}
      <section aria-label="Inbox">
        <Items {screen} items={plain} />
        {#if screen.data.next}<div class="f-end"><button type="button" class="f-quiet" disabled={screen.host.off} onclick={() => screen.host.showMore()}>Show more</button></div>{/if}
      </section>
    {/if}
  {:else if inbox.unsure.length}
    <section aria-label="Not sure where this goes">
      <div class="f-h"><h3>Not sure where this goes</h3><span class="f-num">{count(inbox.unsure.length + inbox.more)}</span><i></i></div>
      <Items {screen} items={inbox.unsure} form="todo" />
      {#if inbox.more}<div class="f-end"><button type="button" class="f-quiet" onclick={() => screen.go('unsure')}>Show all {count(inbox.unsure.length + inbox.more)}</button></div>{/if}
    </section>
  {/if}
  {@render quiet('waiting', 'Still being read', `Still being read, ${count(inbox.waiting)} to go`, inbox.waiting, inbox.unreadYet)}
  {@render quiet('unsorted', 'Not sorted', `Not sorted, ${count(inbox.unsorted)}`, inbox.unsorted, inbox.unsortedYet)}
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
  {#if inHidden}
    <div class="f-end"><button type="button" class="f-quiet" onclick={toHidden}>{inHidden === 1 ? '1 mail' : `${count(inHidden)} mails`} in hidden folders</button></div>
  {/if}
  {#if empty}
    <div class="empty"><h2>Your inbox is empty</h2><p>New mail appears here.</p></div>
  {:else}
    <div class="f-end"><button type="button" class="f-quiet" onclick={() => screen.go('all')}>Older mail is in All mail</button></div>
  {/if}
{/if}
