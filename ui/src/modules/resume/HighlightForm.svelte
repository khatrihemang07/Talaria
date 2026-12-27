<!-- One highlight being written or changed, every part of it. Kept as a draft until saved. -->
<script lang="ts">
  import { onMount } from 'svelte';
  import { useApp } from '../../shell/store.svelte';
  import type { BodyHost } from '../../lib/modules/types';
  import { grow } from '../../shell/grow';
  import { acts } from './adapter';
  import { changer } from './change.svelte';
  import { inSight } from './inline';
  import type { ResumeHighlight } from './types';

  export type Part = 'title' | 'before' | 'did' | 'with' | 'result' | 'details';

  let {
    entry,
    highlight,
    focus = 'title',
    draftKey,
    host,
    done,
  }: {
    entry: string;
    highlight: ResumeHighlight | null;
    focus?: Part;
    draftKey: string;
    host: BodyHost;
    done: () => void;
  } = $props();
  const change = changer(useApp());

  const saved = $derived({
    title: highlight?.title ?? '',
    before: highlight?.before ?? '',
    did: highlight?.did ?? '',
    with: highlight?.with.join(', ') ?? '',
    result: highlight?.result ?? '',
    details: highlight?.details.join('\n') ?? '',
  });
  const value = $derived({
    ...saved,
    ...(JSON.parse(host.draft(draftKey) || '{}') as Partial<typeof saved>),
  });
  const set = (part: Part, text: string) =>
    host.setDraft(draftKey, JSON.stringify({ ...value, [part]: text }));

  const FIELDS: { part: Part; label: string; hint?: string }[] = [
    { part: 'title', label: 'Short name' },
    { part: 'before', label: 'Before', hint: 'How it was before' },
    { part: 'did', label: 'You did' },
    { part: 'with', label: 'With', hint: 'Tools and techniques, with commas' },
    { part: 'result', label: 'Result', hint: 'What changed, and by how much' },
    { part: 'details', label: 'Also', hint: 'Anything else, one per line' },
  ];

  let form = $state<HTMLFormElement>();
  onMount(() => form?.querySelector<HTMLElement>(`[data-part="${focus}"]`)?.focus());

  function close() {
    host.setDraft(draftKey, undefined);
    done();
  }
  async function save(event?: SubmitEvent) {
    event?.preventDefault();
    if (!value.did.trim() && !value.title.trim()) return;
    const list = (text: string, by: RegExp) =>
      text
        .split(by)
        .map((part) => part.trim())
        .filter(Boolean);
    const ok = await change.run(
      acts.highlightSave({
        id: highlight?.id ?? null,
        entry,
        title: value.title.trim(),
        before: value.before.trim(),
        did: value.did.trim(),
        with: list(value.with, /,/),
        result: value.result.trim(),
        details: list(value.details, /\n/),
      }),
    );
    if (ok) close();
  }
  async function remove() {
    if (highlight && (await change.run(acts.highlightRemove(highlight.id)))) close();
  }
  function keys(event: KeyboardEvent) {
    if (event.key === 'Enter' && (event.metaKey || event.ctrlKey)) {
      event.preventDefault();
      void save();
    } else if (event.key === 'Escape') {
      // Closes the form and keeps what was typed; Cancel is what throws it away.
      event.preventDefault();
      event.stopPropagation();
      done();
    }
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<form class="r-form r-inline" {@attach inSight} aria-label={highlight ? `Edit ${highlight.title}` : 'New highlight'} bind:this={form} onsubmit={save} onkeydown={keys}>
  {#each FIELDS as field (field.part)}
    <label>
      <span class="label">{field.label}</span>
      <textarea class="field" rows="1" data-part={field.part} placeholder={field.hint ?? ''} value={value[field.part]} use:grow={value[field.part]} oninput={(e) => set(field.part, e.currentTarget.value)}></textarea>
    </label>
  {/each}
  {#if change.refused}<p class="err" role="alert">{change.refused}</p>{/if}
  <div class="actions">
    <button type="submit" class="btn primary" disabled={change.off || (!value.did.trim() && !value.title.trim())}>Save</button>
    <button type="button" class="btn" onclick={close}>Cancel</button>
    {#if highlight}<button type="button" class="btn plain r-danger" disabled={change.off} onclick={remove}>Remove</button>{/if}
  </div>
</form>
