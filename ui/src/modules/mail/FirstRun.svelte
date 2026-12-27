<!--
  Before sorting is on: what Talaria is doing and how far it is, what AI reads and what it never
  does, and each folder with mail as it will look there, to be put right before anything is shown
  sorted. Nothing here changes Gmail.
-->
<script lang="ts">
  import '../../lib/design/mail-folders.css';
  import { tick, untrack } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import { acts, queries } from './adapter';
  import FolderExample from './FolderExample.svelte';
  import { type Folder, folderIcon, folderTree, guard, mails, send } from './folder-kit.svelte';
  import MovePicker from './MovePicker.svelte';
  import type { MailItem, MailSorting } from './types';

  let { host }: { host: ScreenHost } = $props();

  const EXAMPLES = 3;
  let sorting = $state.raw<MailSorting | null>(null);
  let tree = $state.raw<Folder[]>([]);
  let failed = $state(false);
  let element = $state<HTMLElement>();
  const once = guard();

  let turn = 0;
  async function read() {
    const mine = ++turn;
    try {
      const got = await queries.sorting(host.query);
      const folders = await folderTree(host, got);
      if (mine !== turn) return;
      [sorting, tree, failed] = [got, folders, false];
      await restore();
    } catch {
      if (mine === turn) failed = true;
    }
  }
  $effect(() => {
    host.data();
    untrack(() => void read());
  });
  // Reading goes on behind, so it is asked how far it is.
  $effect(() => {
    if (!sorting?.left) return;
    const timer = setInterval(() => void read(), 3000);
    return () => clearInterval(timer);
  });

  const inFolders = $derived(sorting?.folders.reduce((n, f) => n + f.count, 0) ?? 0);
  const readSoFar = $derived(inFolders + (sorting?.unsureCount ?? 0));
  const filled = $derived(sorting?.folders.filter((f) => f.count) ?? []);
  const empty = $derived(sorting?.folders.filter((f) => !f.count) ?? []);
  const spent = $derived.by(() => {
    const ai = sorting?.ai;
    if (!ai?.requests) return '';
    const cost = ai.usd === null ? '' : `, about $${ai.usd < 0.01 ? '0.01' : ai.usd.toFixed(2)}`;
    return `${ai.requests === 1 ? '1 request' : `${ai.requests} requests`} to AI so far${cost}.`;
  });

  /** The row whose mail is being placed, so that focus has somewhere to go when it leaves. */
  let placing = -1;
  const buttons = () => [...(element?.querySelectorAll<HTMLElement>('[data-place]') ?? [])];
  async function restore() {
    if (placing < 0) return;
    await tick();
    if (document.activeElement !== document.body) return;
    const all = buttons();
    all[Math.min(placing, all.length - 1)]?.focus({ preventScroll: true });
    placing = -1;
  }
  function place(item: MailItem, button: HTMLElement) {
    placing = buttons().indexOf(button);
    host.panel({ label: 'Move to', kind: 'modal', component: MovePicker, props: { ids: [item.id] } }, button);
  }
  const turnOn = () => once.run(() => send(host, acts.sortingOn()));
</script>

{#snippet rows(items: MailItem[], verb: string)}
  <ul class="mf-rows">
    {#each items as item (item.id)}
      <FolderExample {item}>
        {#snippet action()}
          <button type="button" class="btn plain mf-small" data-place aria-label="{verb} {item.headline}" disabled={host.off} onclick={(e) => place(item, e.currentTarget)}>{verb}</button>
        {/snippet}
      </FolderExample>
    {/each}
  </ul>
{/snippet}

<div class="mf-first" class:phone={host.phone} bind:this={element}>
  <div class="mf-page">
    <header>
      <h1>Your mail, sorted</h1>
      <p>This is where your mail would go. Correct anything in the wrong place, then turn sorting on. Nothing is moved, marked or deleted in Gmail, and you can turn sorting off again.</p>
    </header>

    {#if failed && !sorting}
      <p class="err" role="alert">How far sorting is could not be read. <button type="button" class="link" onclick={read}>Try again</button></p>
    {:else if !sorting}
      <p class="sub" role="status">Reading</p>
    {:else}
      <section class="mf-progress" aria-label="Progress">
        <p role="status">
          {#if sorting.left}
            <b>{readSoFar} read, {sorting.left} to go.</b> Talaria is reading your mail, newest first. You can turn sorting on now; the rest is sorted as it is read.
          {:else if readSoFar}
            <b>All read.</b> {mails(inFolders)} {inFolders === 1 ? 'has' : 'have'} a folder{sorting.unsureCount ? `, ${sorting.unsureCount} ${sorting.unsureCount === 1 ? 'is' : 'are'} not sure` : ''}.
          {:else}
            <b>No mail to sort yet.</b> New mail is sorted as it arrives.
          {/if}
        </p>
        {#if sorting.left}
          <progress max={readSoFar + sorting.left} value={readSoFar} aria-label="Mail read"></progress>
        {/if}
      </section>

      <section class="mf-ai" aria-label="What AI reads">
        <Icon name="shield" />
        <div>
          <p>Your AI connection is sent the sender, subject, date and words of a mail to place it. <b>Codes and password resets are recognised on your Mac and never sent</b>, nor is mail from senders you keep from AI.</p>
          <p class="sub">{spent} <button type="button" class="link" onclick={() => host.openSettings('reading')}>What is read, and turning it off</button></p>
        </div>
      </section>

      {#if sorting.unsureCount}
        <section class="mf-card mf-unsure" aria-label="Not sure">
          <div class="mf-head"><Icon name="question" /><b>Not sure</b><span class="mf-n">{mails(sorting.unsureCount)}</span></div>
          <p class="sub">Talaria could not tell where these go. They stay in your inbox until you place them.</p>
          {@render rows(sorting.unsure.slice(0, EXAMPLES), 'Place')}
          {#if sorting.unsureCount > EXAMPLES}<p class="sub">And {sorting.unsureCount - EXAMPLES} more in your inbox.</p>{/if}
        </section>
      {/if}

      {#each filled as f (f.id)}
        {@const folder = tree.find((t) => t.id === f.id)}
        <section class="mf-card" aria-label={f.name}>
          <div class="mf-head"><Icon name={folderIcon(folder?.icon ?? '')} /><b>{f.name}</b><span class="mf-n">{mails(f.count)}</span></div>
          {#if folder?.about}<p class="sub">{folder.about}</p>{/if}
          {@render rows(f.items.slice(0, EXAMPLES), 'Change')}
          {#if f.count > EXAMPLES}<p class="sub">And {f.count - EXAMPLES} more.</p>{/if}
        </section>
      {/each}
      {#if empty.length && filled.length}
        <p class="sub">Nothing yet in {empty.map((f) => f.name).join(', ')}.</p>
      {/if}
    {/if}

    <div class="mf-firstfoot">
      <button type="button" class="btn primary" disabled={!sorting || host.off || once.busy} onclick={turnOn}>Turn on sorting</button>
    </div>
  </div>
</div>
