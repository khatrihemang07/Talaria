<!-- Links to apply to, pasted in any number. -->
<script lang="ts">
  import { tick } from 'svelte';
  import Switch from '../../lib/design/Switch.svelte';
  import type { BodyHost } from '../../lib/modules/types';
  import { grow } from '../../shell/grow';
  import { NEW } from './adapter';
  import { pasted } from './links';
  import type { ApplyResume } from './types';

  let { resumes, host }: { resumes: ApplyResume[]; host: BodyHost } = $props();

  const key = (name: string) => `apply:${NEW}:${name}`;
  const value = $derived(host.draft(key('links')) ?? '');
  const review = $derived(!!host.draft(key('review')));
  const invalid = $derived(host.problem?.field === 'apply-links' || undefined);

  function typed(text: string) {
    host.setDraft(key('links'), text || undefined);
    host.clearProblem();
  }

  async function paste(event: ClipboardEvent & { currentTarget: HTMLTextAreaElement }) {
    const text = event.clipboardData?.getData('text') ?? '';
    if (!/https?:\/\//.test(text)) return;
    event.preventDefault();
    const box = event.currentTarget;
    const next = pasted(box.value, box.selectionStart, box.selectionEnd, text);
    typed(next.value);
    await tick();
    box.setSelectionRange(next.caret, next.caret);
  }
</script>

<div>
  <label class="label" for="apply-links">Links</label>
  <textarea
    class="field links"
    id="apply-links"
    rows="6"
    data-first
    autocapitalize="off"
    autocomplete="off"
    spellcheck="false"
    placeholder="Paste links to job postings"
    aria-invalid={invalid}
    {value}
    use:grow={value}
    oninput={(e) => typed(e.currentTarget.value)}
    onpaste={paste}
  ></textarea>
  {#if invalid}<div class="err" role="alert" data-problem>{host.problem?.message}</div>{/if}
</div>
<!-- Pressing anywhere on the row presses the switch. -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="set" onclick={(e) => { if (!(e.target as Element).closest('button')) host.setDraft(key('review'), review ? undefined : 'yes'); }}>
  <div class="l">
    <b>Review before sending</b>
    <small>Each form is filled, then waits for you.</small>
  </div>
  <Switch label="Review before sending" checked={review} onchange={(on) => host.setDraft(key('review'), on ? 'yes' : undefined)} />
</div>
{#if resumes.length}
  <div class="set">
    <label class="l" for="apply-resume"><b>Resume</b></label>
    <select class="field" id="apply-resume" value={host.draft(key('resume')) ?? ''} onchange={(e) => host.setDraft(key('resume'), e.currentTarget.value || undefined)}>
      <option value="">Best match first</option>
      {#each resumes as r (r.id)}<option value={r.id}>{r.name}</option>{/each}
    </select>
  </div>
{/if}
