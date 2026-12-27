<!--
  Where the chosen mails belong. A folder with sections is a heading over them, since mail lies in
  a section. Moving also says what mail of the same sort does, which the answer tells.
-->
<script lang="ts">
  import '../../lib/design/mail-folders.css';
  import { onMount, tick } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import Switch from '../../lib/design/Switch.svelte';
  import type { PanelHost, ScreenHost } from '../../lib/modules/types';
  import { acts } from './adapter';
  import { type Folder, folderIcon, folderTree, guard, send } from './folder-kit.svelte';

  let { host, ids, close, moved }: { host: ScreenHost; ids: string[]; close?: () => void; moved?: () => void } =
    $props();
  const leave = () => (close ?? (host as Partial<PanelHost>).close)?.();

  let folders = $state.raw<Folder[] | null>(null);
  let filter = $state('');
  /** Not to teach by this move: the same sort of mail stays, and comes, where it did. */
  let only = $state(false);
  let naming = $state(false);
  let name = $state('');
  let failed = $state(false);
  let list = $state<HTMLElement>();
  let field = $state<HTMLInputElement>();
  const alone = $derived(ids.length === 1 ? 'Only this one' : `Only these ${ids.length}`);
  const once = guard();
  const off = $derived(host.off || once.busy);

  async function read() {
    try {
      folders = await folderTree(host);
      failed = false;
    } catch {
      failed = true;
    }
  }
  onMount(() => void read());

  const shown = $derived.by(() => {
    const q = filter.trim().toLowerCase();
    return (folders ?? [])
      .filter((f) => !f.hidden)
      .flatMap((f) => {
        const whole = f.name.toLowerCase().includes(q);
        const sections = f.sections.filter((s) => whole || s.name.toLowerCase().includes(q));
        const itself = f.sections.length ? sections.length > 0 : whole;
        return itself ? [{ ...f, sections }] : [];
      });
  });

  const move = (section: string) =>
    once.run(async () => {
      if (!(await send(host, acts.move(ids, section, only)))) return;
      moved?.();
      leave();
    });

  async function start() {
    naming = true;
    name = filter.trim();
    await tick();
    field?.focus();
  }
  function create(event: SubmitEvent) {
    event.preventDefault();
    if (!name.trim()) return field?.focus();
    void once.run(async () => {
      const input = { name: name.trim(), about: '', ids };
      if (!(await send(host, acts.folderSave(input)))) return;
      moved?.();
      leave();
    });
  }
  /** Return takes the first that matches what was typed. */
  function keyed(e: KeyboardEvent) {
    if (e.key !== 'Enter') return;
    e.preventDefault();
    if (filter.trim()) list?.querySelector<HTMLButtonElement>('button:not(:disabled)')?.click();
  }
</script>

<header class="mh">
  <b>Move to</b><span class="pos"></span>
  <button type="button" class="ibtn" aria-label="Close" data-first={host.phone ? true : undefined} onclick={leave}><Icon name="close" /></button>
</header>
<div class="mbody">
  <div class="mc mf-move">
    <input class="field" type="search" aria-label="Filter folders" placeholder="Type to filter" autocomplete="off" enterkeyhint="go" data-first={host.phone ? undefined : true} bind:value={filter} onkeydown={keyed} />
    {#if !naming}
      <div class="mf-only">
        <span><b>{alone}</b><small>Mail like it from the same sender {only ? 'stays where it is' : 'moves too, now and later'}.</small></span>
        <Switch label={alone} checked={only} onchange={(value) => (only = value)} />
      </div>
    {/if}
    <div class="mf-picks" bind:this={list}>
      {#each shown as f (f.id)}
        {#if f.sections.length}
          <div role="group" aria-label={f.name}>
            <div class="mf-pickhead"><Icon name={folderIcon(f.icon)} /><span>{f.name}</span></div>
            {#each f.sections as s (s.id)}
              <button type="button" class="mf-pick sub" aria-label="{f.name}, {s.name}" disabled={off} onclick={() => move(s.id)}><span>{s.name}</span></button>
            {/each}
          </div>
        {:else}
          <button type="button" class="mf-pick" disabled={off} onclick={() => move(f.id)}><Icon name={folderIcon(f.icon)} /><span>{f.name}</span></button>
        {/if}
      {/each}
      {#if failed}
        <p class="sub" role="alert">The folders could not be read. <button type="button" class="link" onclick={read}>Try again</button></p>
      {:else if !folders}
        <p class="sub" role="status">Reading your folders</p>
      {:else if !shown.length}
        <p class="sub" role="status">No folder by that name.</p>
      {/if}
    </div>
    {#if naming}
      <form class="mf-newname" onsubmit={create}>
        <input class="field" aria-label="Folder name" placeholder="Folder name" autocomplete="off" maxlength="40" bind:value={name} bind:this={field} />
        <button type="submit" class="btn primary" disabled={off}>Create and move</button>
      </form>
    {:else}
      <button type="button" class="btn mf-start" disabled={host.off} onclick={start}><Icon name="plus" />New folder</button>
    {/if}
  </div>
</div>
