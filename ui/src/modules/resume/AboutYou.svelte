<!-- Settings: who the resume says the user is. -->
<script lang="ts">
  import { SETTING } from '../../shell/setting-names';
  import { useApp } from '../../shell/store.svelte';
  import { grow } from '../../shell/grow';
  import { acts } from './adapter';
  import { changer } from './change.svelte';
  import type { ResumeAbout } from './types';

  let { about }: { about: ResumeAbout } = $props();
  const change = changer(useApp());

  /** What was typed and not saved, over what is saved. */
  let edits = $state<Partial<Record<keyof ResumeAbout, string>>>({});
  const text = (key: keyof ResumeAbout) => {
    const saved = about[key];
    return edits[key] ?? (Array.isArray(saved) ? saved.join('\n') : saved);
  };
  const changed = $derived(Object.keys(edits).length > 0);
  const FIELDS: [keyof ResumeAbout, string, string, string][] = [
    ['name', 'Name', 'text', 'name'],
    ['title', 'What you call yourself', 'text', 'organization-title'],
    ['place', 'Place', 'text', 'address-level2'],
    ['email', 'Email', 'email', 'email'],
    ['phone', 'Phone', 'tel', 'tel'],
  ];

  async function save(event: SubmitEvent) {
    event.preventDefault();
    const links = text('links')
      .split('\n')
      .map((l) => l.trim())
      .filter(Boolean);
    const next = {
      name: text('name').trim(),
      title: text('title').trim(),
      place: text('place').trim(),
      email: text('email').trim(),
      phone: text('phone').trim(),
      links,
    };
    if (await change.run(acts.aboutSave(next))) edits = {};
  }
</script>

<div class="group" data-set={SETTING.resumeAbout}>
  <h3 class="sr">About you</h3>
  <form class="r-form" aria-label="About you" onsubmit={save}>
    <div class="r-pair">
      {#each FIELDS as [key, label, type, complete] (key)}
        <label>
          <span class="label">{label}</span>
          <input class="field" {type} autocomplete={complete as AutoFill} value={text(key)} oninput={(e) => (edits[key] = e.currentTarget.value)} />
        </label>
      {/each}
    </div>
    <label>
      <span class="label">Links, one per line</span>
      <textarea class="field" rows="2" autocapitalize="off" spellcheck="false" value={text('links')} use:grow={text('links')} oninput={(e) => (edits.links = e.currentTarget.value)}></textarea>
    </label>
    {#if change.refused}<p class="err" role="alert">{change.refused}</p>{/if}
    {#if changed}
      <div class="actions">
        <button type="submit" class="btn primary" disabled={change.off}>Save</button>
        <button type="button" class="btn" onclick={() => (edits = {})}>Cancel</button>
      </div>
    {/if}
  </form>
</div>
