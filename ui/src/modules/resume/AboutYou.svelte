<!-- Settings: who the resume says the user is. -->
<script lang="ts">
  import { SETTING } from '../../shell/setting-names';
  import { useApp } from '../../shell/store.svelte';
  import { found } from '../../settings/mark';
  import { grow } from '../../shell/grow';
  import { acts } from './adapter';
  import { changer } from './change.svelte';
  import type { ResumeAbout } from './types';

  let { about }: { about: ResumeAbout } = $props();
  const app = useApp();
  const change = changer(app);

  /** What was typed and not saved, over what is saved; kept over going Back. */
  const KEY = 'resume:about';
  type Edits = Partial<Record<keyof ResumeAbout, string>>;
  const edits = $derived<Edits>(JSON.parse(app.drafts.get(KEY) || '{}'));
  const keep = (next: Edits) =>
    app.drafts.set(KEY, Object.keys(next).length ? JSON.stringify(next) : undefined);
  const text = (key: keyof ResumeAbout) => {
    const saved = about[key];
    return edits[key] ?? (Array.isArray(saved) ? saved.join('\n') : saved);
  };
  const changed = $derived(Object.keys(edits).length > 0);
  const FIELDS: [keyof ResumeAbout, string, string, string, string?][] = [
    ['name', 'Name', 'text', 'name', SETTING.resumeName],
    ['title', 'What you call yourself', 'text', 'organization-title'],
    ['place', 'Place', 'text', 'address-level2'],
    ['email', 'Email', 'email', 'email', SETTING.resumeEmail],
    ['phone', 'Phone', 'tel', 'tel', SETTING.resumePhone],
  ];
  let wrong = $state('');
  let form = $state<HTMLFormElement>();

  function typed(key: keyof ResumeAbout, value: string) {
    keep({ ...edits, [key]: value });
    if (key === 'email') wrong = '';
  }

  async function save(event: SubmitEvent) {
    event.preventDefault();
    const email = text('email').trim();
    if (email && !/^[^\s@]+@[^\s@]+$/.test(email)) {
      wrong = 'Enter a whole address, such as you@example.com.';
      form?.querySelector<HTMLElement>('[type="email"]')?.focus();
      return;
    }
    const links = text('links')
      .split('\n')
      .map((l) => l.trim())
      .filter(Boolean);
    const next = {
      name: text('name').trim(),
      title: text('title').trim(),
      place: text('place').trim(),
      email,
      phone: text('phone').trim(),
      links,
    };
    if (await change.run(acts.aboutSave(next))) keep({});
  }
</script>

<div class="group" data-set={SETTING.resumeAbout}>
  <h3 class="sr">About you</h3>
  <form class="r-form" aria-label="About you" novalidate bind:this={form} onsubmit={save}>
    <div class="r-pair">
      {#each FIELDS as [key, label, type, complete, setting] (key)}
        <label data-set={setting} {@attach found(app, setting ?? '')}>
          <span class="label">{label}</span>
          <input class="field" {type} autocomplete={complete as AutoFill} aria-invalid={key === 'email' && wrong ? true : undefined} value={text(key)} oninput={(e) => typed(key, e.currentTarget.value)} />
          {#if key === 'email' && wrong}<span class="err" role="alert">{wrong}</span>{/if}
        </label>
      {/each}
    </div>
    <label data-set={SETTING.resumeLinks} {@attach found(app, SETTING.resumeLinks)}>
      <span class="label">Links, one per line</span>
      <textarea class="field" rows="2" autocapitalize="off" spellcheck="false" value={text('links')} use:grow={text('links')} oninput={(e) => typed('links', e.currentTarget.value)}></textarea>
    </label>
    {#if change.refused}<p class="err" role="alert">{change.refused}</p>{/if}
    {#if changed}
      <div class="actions">
        <button type="submit" class="btn primary" disabled={change.off}>Save</button>
        <button type="button" class="btn" onclick={() => { keep({}); wrong = ''; }}>Cancel</button>
      </div>
    {/if}
  </form>
</div>
