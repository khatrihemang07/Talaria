<!--
  Managing folders. Each change is made at once and can be undone; merging and removing first say
  what happens to the mails. In a panel it has a header of its own, in Settings none.
-->
<script lang="ts">
  import '../../lib/design/mail-folders.css';
  import { tick, untrack } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import type { PanelHost, ScreenHost } from '../../lib/modules/types';
  import { grow } from '../../shell/grow';
  import { acts } from './adapter';
  import FolderAdd from './FolderAdd.svelte';
  import FolderOffer from './FolderOffer.svelte';
  import { type Folder, folderIcon, folderTree, guard, mails, send } from './folder-kit.svelte';

  let { host, close, plain = false, add = false }: { host: ScreenHost; close?: () => void; plain?: boolean; add?: boolean } = $props();
  const leave = $derived(close ?? (host as Partial<PanelHost>).close);

  let folders = $state.raw<Folder[] | null>(null);
  let failed = $state(false);
  let adding = $state(untrack(() => add));
  /** The folder or section whose choices of where to go are open. */
  let open = $state('');
  /** The folder whose sentence was just changed, and to what. */
  let offer = $state<{ id: string; about: string } | null>(null);
  let element = $state<HTMLElement>();
  const once = guard();
  const off = $derived(host.off || once.busy);

  let turn = 0;
  async function read() {
    const mine = ++turn;
    try {
      const got = await folderTree(host);
      if (mine === turn) [folders, failed] = [got, false];
    } catch {
      if (mine === turn) failed = true;
    }
  }
  $effect(() => {
    host.data();
    untrack(() => void read());
  });

  const at = (key: string) => element?.querySelector<HTMLElement>(`[data-f="${CSS.escape(key)}"]`);
  /** What was pressed may have moved, gone off or gone: focus stays here. */
  async function refocus(key: string) {
    await tick();
    const found = at(key);
    const usable = found && !found.matches(':disabled') ? found : null;
    (usable ?? at(key.replace(/^up-/, 'down-')) ?? at('add') ?? element)?.focus({ preventScroll: true });
  }

  async function act(change: { name: string; input: unknown }, key?: string) {
    let done = false;
    await once.run(async () => {
      done = await send(host, change);
      await read();
    });
    if (key) await refocus(key);
    return done;
  }

  /** Where codes lie: it, and so the folder that holds it, stays as it is. */
  const CODES = 'accounts/codes';
  const holdsCodes = (f: Folder) => f.id === CODES || f.sections.some((s) => s.id === CODES);

  type Named = { id: string; name: string; about: string };
  /** Saved on leaving the field; a refused one goes back to what it was. */
  async function save(of: Named, field: 'name' | 'about', input: HTMLInputElement | HTMLTextAreaElement) {
    const value = input.value.trim();
    if (value === of[field]) return;
    const next = { id: of.id, name: of.name, about: of.about, [field]: value };
    const done = await send(host, acts.folderSave(next));
    if (!done) input.value = of[field];
    else {
      // A section's sentence is not changed here.
      if (field === 'about') offer = { id: of.id, about: value };
      await read();
    }
  }
  function keyed(e: KeyboardEvent & { currentTarget: HTMLInputElement | HTMLTextAreaElement }, was: string) {
    if (e.key === 'Enter') e.currentTarget.blur();
    else if (e.key === 'Escape' && e.currentTarget.value !== was) e.currentTarget.value = was;
    else return;
    e.preventDefault();
    e.stopPropagation();
  }

  function reorder(f: Folder, by: -1 | 1) {
    const all = folders!;
    const i = all.findIndex((x) => x.id === f.id);
    const before = by < 0 ? all[i - 1]!.id : (all[i + 2]?.id ?? null);
    void act(acts.folderOrder(f.id, null, before), `${by < 0 ? 'up' : 'down'}-${f.id}`);
  }

  // Back closes the open choices before the dialog. In Settings it is the pages that step back.
  $effect(() => {
    if (plain || !open) return;
    host.backStep(() => {
      open = '';
      return true;
    });
    return () => host.backStep(null);
  });

  async function choose(key: string) {
    open = open === key ? '' : key;
    await tick();
    if (open) element?.querySelector<HTMLElement>('.mf-where button')?.focus({ preventScroll: true });
  }
  const confirm = (title: string, text: string, yes: string, run: () => void) =>
    host.confirm(title, `${text} Nothing changes in Gmail. You can undo this.`, yes, run);

  /** Where a folder's mail can go. One without sections cannot go into one that has them. */
  function targets(f: Folder) {
    return (folders ?? [])
      .filter((g) => g.id !== f.id)
      .flatMap((g) =>
        f.sections.length || !g.sections.length
          ? [{ id: g.id, name: g.name }]
          : g.sections
              .filter((s) => s.id !== CODES)
              .map((s) => ({ id: s.id, name: `${g.name}, ${s.name}` })),
      );
  }
  function merge(f: Folder, into: { id: string; name: string }) {
    const sectioned = !!folders?.find((g) => g.id === into.id)?.sections.length;
    const what =
      f.sections.length && sectioned
        ? `Its ${f.sections.length === 1 ? 'section becomes a section' : 'sections become sections'} of ${into.name}, with ${mails(f.count)} in ${f.count === 1 ? 'it' : 'them'}.`
        : f.count
          ? `Its ${mails(f.count)} ${f.count === 1 ? 'moves' : 'move'} to ${into.name}${f.sections.length ? ', and its sections go' : ''}.`
          : `It holds no mail now. Older mail Talaria remembers goes to ${into.name}.`;
    confirm(
      `Merge ${f.name} into ${into.name}?`,
      `${what} New mail of the same sort follows. ${f.name} and its sentence are then gone.`,
      'Merge',
      () => {
        open = '';
        void act(acts.folderMerge(f.id, into.id), `name-${into.id}`);
      },
    );
  }
  function remove(f: Folder) {
    confirm(`Remove ${f.name}?`, 'It holds no mail, so none moves.', 'Remove', () => {
      void act(acts.folderRemove(f.id), 'add').then((done) => {
        // Mail too old to be shown may still be in it.
        if (!done) open = f.id;
      });
    });
  }

  type Section = Folder['sections'][number];
  const held = (s: Section) => (s.count === null ? 'Its mail' : `Its ${mails(s.count)}`);
  function sectionTo(f: Folder, s: Section, to: Folder) {
    const go = () => {
      open = '';
      void act(acts.folderOrder(s.id, to.id, null), `name-${to.id}`);
    };
    // A folder's own mail goes into its first section.
    if (to.sections.length || !to.count) return go();
    confirm(
      `Move ${s.name} to ${to.name}?`,
      `${held(s)} ${s.count === 1 ? 'goes' : 'go'} along. The ${mails(to.count)} already in ${to.name} will lie in ${s.name} too.`,
      'Move',
      go,
    );
  }
  function sectionInto(f: Folder, s: Section, into: Section) {
    confirm(
      `Merge ${s.name} into ${into.name}?`,
      `${held(s)} ${s.count === 1 ? 'moves' : 'move'} to ${into.name}, and new mail of the same sort follows. ${s.name} and its sentence are then gone.`,
      'Merge',
      () => {
        open = '';
        void act(acts.folderMerge(s.id, into.id), `name-${f.id}`);
      },
    );
  }
</script>

{#if !plain}
  <header class="mh">
    <b>Manage folders</b><span class="pos"></span>
    <button type="button" class="ibtn" aria-label="Close" data-first onclick={() => leave?.()}><Icon name="close" /></button>
  </header>
{/if}
<div class={plain ? 'mf-plain' : 'mbody'}>
  <div class="mf-manage" bind:this={element} tabindex="-1">
    <p class="sub">Each folder has a sentence that says what goes in it. Talaria sorts new mail by these.</p>
    {#if host.off}<p class="sub" role="status">Folders cannot be changed now. They can be once your Mac answers.</p>{/if}
    {#if failed}
      <p class="err" role="alert">The folders could not be read. <button type="button" class="link" onclick={read}>Try again</button></p>
    {:else if !folders}
      <p class="sub" role="status">Reading your folders</p>
    {:else if !folders.length}
      <p class="sub">Folders are made once a Google account is connected.</p>
    {/if}
    {#each folders ?? [] as f, i (f.id)}
      <section class="mf-card" class:hidden={f.hidden} aria-label={f.name}>
        <div class="mf-head">
          <Icon name={folderIcon(f.icon)} />
          <input class="field mf-name" data-f="name-{f.id}" aria-label="Folder name" maxlength="40" autocomplete="off" enterkeyhint="done" value={f.name} readonly={host.off} onchange={(e) => save(f, 'name', e.currentTarget)} onkeydown={(e) => keyed(e, f.name)} />
        </div>
        <textarea class="field mf-about" rows="1" aria-label="What goes in {f.name}" maxlength="200" value={f.about} use:grow={f.about} readonly={host.off} onchange={(e) => save(f, 'about', e.currentTarget)} onkeydown={(e) => keyed(e, f.about)}></textarea>
        {#if offer?.id === f.id}
          {#key offer.about}
            <FolderOffer {host} folder={f} about={offer.about} done={() => { offer = null; void read(); void refocus(`name-${f.id}`); }} />
          {/key}
        {/if}
        {#if f.sections.length}
          <ul class="mf-sections">
            {#each f.sections as s (s.id)}
              <li>
                <div class="mf-line">
                  <input class="field mf-sname" data-f="name-{s.id}" aria-label="Section name, {s.name}" maxlength="40" autocomplete="off" enterkeyhint="done" value={s.name} readonly={host.off} onchange={(e) => save(s, 'name', e.currentTarget)} onkeydown={(e) => keyed(e, s.name)} />
                  {#if s.count !== null}<small>{mails(s.count)}</small>{/if}
                  {#if s.id !== CODES}
                    <button type="button" class="btn plain mf-small" aria-label="Move or merge {s.name}" aria-expanded={open === s.id} disabled={host.off} onclick={() => choose(s.id)}>Move or merge</button>
                  {/if}
                </div>
                {#if open === s.id}
                  <div class="mf-where">
                    <div role="group" aria-label="Move to folder">
                      <b>Move to folder</b>
                      {#each folders!.filter((g) => g.id !== f.id && !g.hidden) as g (g.id)}
                        <button type="button" class="btn" disabled={off} onclick={() => sectionTo(f, s, g)}>{g.name}</button>
                      {/each}
                    </div>
                    {#if f.sections.some((t) => t.id !== s.id && t.id !== CODES)}
                      <div role="group" aria-label="Merge into">
                        <b>Merge into</b>
                        {#each f.sections.filter((t) => t.id !== s.id && t.id !== CODES) as t (t.id)}
                          <button type="button" class="btn" disabled={off} onclick={() => sectionInto(f, s, t)}>{t.name}</button>
                        {/each}
                      </div>
                    {/if}
                  </div>
                {/if}
              </li>
            {/each}
          </ul>
        {/if}
        <div class="mf-foot">
          <span>{mails(f.count)}{f.hidden ? ' · hidden' : ''}</span>
          <button type="button" class="ibtn" data-f="up-{f.id}" aria-label="Move {f.name} up" disabled={i === 0 || off} onclick={() => reorder(f, -1)}><Icon name="up" /></button>
          <button type="button" class="ibtn" data-f="down-{f.id}" aria-label="Move {f.name} down" disabled={i === folders!.length - 1 || off} onclick={() => reorder(f, 1)}><Icon name="down" /></button>
          <button type="button" class="btn mf-small" data-f="hide-{f.id}" aria-label="{f.hidden ? 'Show' : 'Hide'} {f.name}" disabled={off} onclick={() => act(acts.folderHide(f.id, !f.hidden), `hide-${f.id}`)}>{f.hidden ? 'Show' : 'Hide'}</button>
          {#if holdsCodes(f)}
            <!-- Neither merged nor removed. -->
          {:else if f.count || f.sections.length}
            <button type="button" class="btn mf-small" aria-label="Merge or remove {f.name}" aria-expanded={open === f.id} disabled={host.off} onclick={() => choose(f.id)}>Merge or remove</button>
          {:else}
            <button type="button" class="btn mf-small" aria-label="Remove {f.name}" disabled={off} onclick={() => remove(f)}>Remove</button>
          {/if}
        </div>
        {#if f.hidden}<p class="sub">Not in the sidebar. Mail is still sorted into it.</p>{/if}
        {#if open === f.id}
          <div class="mf-where">
            <div role="group" aria-label="Its mail goes to">
              <b>To remove it, choose where its mail goes</b>
              {#each targets(f) as t (t.id)}
                <button type="button" class="btn" disabled={off} onclick={() => merge(f, t)}>{t.name}</button>
              {/each}
            </div>
          </div>
        {/if}
      </section>
    {/each}
    {#if adding && folders}
      <FolderAdd {host} done={(made) => { adding = false; if (made) void read(); void refocus('add'); }} />
    {:else if folders?.length}
      <button type="button" class="btn primary mf-start" data-f="add" disabled={host.off} onclick={() => (adding = true)}><Icon name="plus" />Add folder</button>
    {/if}
  </div>
</div>
