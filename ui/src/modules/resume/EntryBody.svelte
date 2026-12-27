<!-- One entry: its details, its repository and its highlights. -->
<script lang="ts">
  import { tick, untrack } from 'svelte';
  import type { BodyHost, ItemRead } from '../../lib/modules/types';
  import { useApp } from '../../shell/store.svelte';
  import { acts } from './adapter';
  import { changer } from './change.svelte';
  import EntryFields, { type EntryValue, inputOf, entryValue, wrong } from './EntryFields.svelte';
  import HighlightCard from './HighlightCard.svelte';
  import HighlightForm from './HighlightForm.svelte';
  import { markSeenOnLeaving } from './seen';
  import State from './State.svelte';
  import type { ResumeEntry } from './types';
  import { counted, ENTRY_KINDS, freshFirst, isFresh, joined, when } from './words';

  let { read, host }: { read: ItemRead<ResumeEntry>; host: BodyHost } = $props();
  const app = useApp();
  const saving = changer(app);
  const repo = changer(app);
  const removing = changer(app);

  const entry = $derived(read.state === 'missing' ? undefined : read.value);
  const suggested = $derived(entry?.highlights.filter((h) => h.mark === 'suggested') ?? []);

  const editKey = $derived(`resume:entry:${entry?.id}`);
  const addKey = $derived(`resume:highlight:new:${entry?.id}`);
  const editing = $derived(host.draft(editKey) !== undefined);
  const value = $derived<EntryValue | null>(
    entry ? { ...entryValue(entry), ...JSON.parse(host.draft(editKey) || '{}') } : null,
  );
  let problem = $state<ReturnType<typeof wrong>>(null);
  let adding = $state(false);
  const showAdd = $derived(adding || host.draft(addKey) !== undefined);

  let root = $state<HTMLElement>();
  const saw = markSeenOnLeaving(untrack(() => host), () => root);
  $effect(() => saw(entry?.highlights.filter(isFresh).map((h) => h.id) ?? []));

  async function focus(selector: string) {
    await tick();
    root?.querySelector<HTMLElement>(selector)?.focus();
  }
  function set(patch: Partial<EntryValue>) {
    host.setDraft(editKey, JSON.stringify({ ...value, ...patch }));
    problem = null;
  }
  async function edit() {
    host.setDraft(editKey, '{}');
    await focus('#resume-entry-name');
  }
  function cancel() {
    host.setDraft(editKey, undefined);
    problem = null;
    void focus('[data-edit-details]');
  }
  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (!entry || !value) return;
    problem = wrong(value);
    if (problem) return void document.getElementById(problem.field)?.focus();
    if (await saving.run(acts.entrySave(inputOf(entry.id, value)))) cancel();
  }
  async function added() {
    adding = false;
    await focus('[data-add]');
  }
  const remove = () =>
    entry && host.run({ label: 'Remove', act: () => acts.entryRemove(entry.id) });
</script>

{#if !entry || !value}
  <State {read} gone="That entry is no longer here." />
{:else}
  <div class="r-entrybody" bind:this={root}>
    {#if editing}
      <form class="r-form" aria-label="Details" onsubmit={save}>
        <EntryFields {value} {set} {problem} />
        {#if saving.refused}<p class="err" role="alert">{saving.refused}</p>{/if}
        <div class="actions">
          <button type="submit" class="btn primary" disabled={saving.off}>Save details</button>
          <button type="button" class="btn" onclick={cancel}>Cancel</button>
        </div>
      </form>
    {:else}
      <div class="r-details">
        <p class="grow">
          <span class="sub">{joined(ENTRY_KINDS[entry.kind], entry.place)}</span>
          {#if entry.link}<span class="sub sel r-link">{entry.link}</span>{/if}
        </p>
        <button type="button" class="btn" data-edit-details disabled={host.off} onclick={edit}>Edit details</button>
      </div>
    {/if}

    {#if entry.repo}
      <section class="r-repo" aria-label="Repository">
        <div class="grow">
          <b class="sel">{entry.repo}</b>
          {#if entry.reading}
            <span class="sub" role="status"><span class="spin" aria-hidden="true"></span> Reading the repository</span>
          {:else if entry.trouble}
            <span class="err" role="alert">{entry.trouble}</span>
          {:else}
            <span class="sub">{entry.repoRead ? `Last read: ${when(entry.repoRead)}` : 'Not read yet'}</span>
          {/if}
        </div>
        <button type="button" class="btn" disabled={repo.off || entry.reading} onclick={() => repo.run(acts.entryUpdate(entry.id))}>Update from repository</button>
      </section>
      {#if repo.refused}<p class="err" role="alert">{repo.refused}</p>{/if}
    {/if}

    {#if suggested.length}
      <div class="r-suggested" role="status">
        <p class="grow">{counted(suggested.length, 'suggestion')} from the repository. Nothing is used until you keep it.</p>
        <button type="button" class="btn" disabled={repo.off} onclick={() => repo.run(acts.keep(suggested.map((h) => h.id)))}>Keep all</button>
      </div>
    {/if}

    <div class="r-group">
      <h3>Highlights</h3>
      {#each freshFirst(entry.highlights) as highlight (highlight.id)}
        <HighlightCard {highlight} {host} />
      {:else}
        <p class="sub">None yet. Tell it what you did here.</p>
      {/each}
      {#if showAdd}
        <div class="r-hl">
          <HighlightForm entry={entry.id} highlight={null} draftKey={addKey} {host} done={added} />
        </div>
      {:else}
        <button type="button" class="btn r-add" data-add disabled={host.off} onclick={() => (adding = true)}>Add a highlight by hand</button>
      {/if}
    </div>

    <div class="actions more-actions">
      <button type="button" class="btn plain r-danger" disabled={host.off || removing.off} onclick={remove}>Remove entry</button>
    </div>
  </div>
{/if}
