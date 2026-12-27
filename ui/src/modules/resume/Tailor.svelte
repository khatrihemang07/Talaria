<!-- The posting a resume is to be tailored for. Once sent, the page opens as it is made. -->
<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import type { BodyHost } from '../../lib/modules/types';
  import { useApp } from '../../shell/store.svelte';
  import { grow } from '../../shell/grow';
  import { pageId, type ResumeData } from './adapter';

  let { keys, missing, host }: { keys: { company: string; title: string; posting: string; before: string }; missing: string | null; host: BodyHost } =
    $props();
  const app = useApp();
  const tailored = $derived((app.moduleData('resume') as ResumeData).overview?.tailored ?? []);
  const posting = $derived(host.draft(keys.posting) ?? '');
  const invalid = $derived(host.problem?.field === 'resume-posting' ? host.problem.message : '');

  const set = (key: string, value: string) => {
    host.setDraft(key, value || undefined);
    host.clearProblem();
  };

  onMount(() => host.setDraft(keys.before, undefined));
  // The engine does not say which page it made, so it is the one that was not there before.
  $effect(() => {
    const before = host.draft(keys.before);
    if (before === undefined) return;
    const known = JSON.parse(before) as string[];
    const made = tailored.find((p) => !known.includes(p.id));
    if (!made) return;
    untrack(() => {
      host.setDraft(keys.before, undefined);
      app.modal.open({ module: 'resume', id: pageId(made.id) });
    });
  });
</script>

{#if missing}<p class="r-suggested" role="status">{missing}</p>{/if}
<div class="r-pair">
  <label>
    <span class="label">Company (optional)</span>
    <input class="field" autocomplete="off" value={host.draft(keys.company) ?? ''} oninput={(e) => set(keys.company, e.currentTarget.value)} />
  </label>
  <label>
    <span class="label">Job title (optional)</span>
    <input class="field" autocomplete="off" value={host.draft(keys.title) ?? ''} oninput={(e) => set(keys.title, e.currentTarget.value)} />
  </label>
</div>
<div>
  <label class="label" for="resume-posting">The posting</label>
  <textarea class="field r-posting" id="resume-posting" rows="8" data-first placeholder="Paste the whole job posting" aria-invalid={invalid ? true : undefined} value={posting} use:grow={posting} oninput={(e) => set(keys.posting, e.currentTarget.value)}></textarea>
  {#if invalid}<div class="err" role="alert" data-problem>{invalid}</div>{/if}
</div>
