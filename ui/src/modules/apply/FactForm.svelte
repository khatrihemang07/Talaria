<!-- One fact being added or changed. -->
<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { grow } from '../../shell/grow';
  import { acts } from './adapter';
  import type { Changer } from './change.svelte';
  import type { ApplyFact } from './types';

  let {
    fact,
    groups,
    change,
    done,
  }: { fact: ApplyFact | null; groups: string[]; change: Changer; done: () => void } = $props();

  // Taken once: what is being written is not overwritten by a later read.
  const was = untrack(() => fact);
  let name = $state(was?.name ?? '');
  let value = $state(was?.value ?? '');
  let group = $state(was?.group ?? '');
  let company = $state(was?.company ?? '');
  let form = $state<HTMLFormElement>();
  onMount(() => form?.querySelector<HTMLElement>(was ? '[name=value]' : '[name=fact]')?.focus());

  async function save(event: SubmitEvent) {
    event.preventDefault();
    const saved = await change.run(
      acts.factSave({
        id: was?.id ?? null,
        name: name.trim(),
        value: value.trim(),
        group: group.trim() || 'Other',
        company: company.trim() || null,
      }),
    );
    if (saved) done();
  }
  async function remove() {
    if (was && (await change.run(acts.factRemove(was.id)))) done();
  }
</script>

<form class="editor" bind:this={form} onsubmit={save}>
  <label><span class="label">What it is</span><input class="field" name="fact" autocomplete="off" required bind:value={name} /></label>
  <label><span class="label">Value</span><textarea class="field" name="value" rows="1" required bind:value use:grow={value} onkeydown={(e) => { if (e.key === 'Enter' && (e.metaKey || e.ctrlKey)) { e.preventDefault(); form?.requestSubmit(); } }}></textarea></label>
  <label><span class="label">Group</span><input class="field" name="group" autocomplete="off" list="apply-groups" bind:value={group} /></label>
  <label><span class="label">Only for this company (optional)</span><input class="field" name="company" autocomplete="off" bind:value={company} /></label>
  <datalist id="apply-groups">{#each groups as g (g)}<option value={g}></option>{/each}</datalist>
  <div class="actions">
    <button type="submit" class="btn primary" disabled={change.off || !name.trim() || !value.trim()}>Save</button>
    <button type="button" class="btn" onclick={done}>Cancel</button>
    {#if was}<button type="button" class="btn danger" disabled={change.off} onclick={remove}>Remove</button>{/if}
  </div>
</form>
