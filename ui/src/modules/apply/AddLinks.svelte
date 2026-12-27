<!-- Links to apply to, pasted in any number, with what each line is. -->
<script lang="ts">
  import { tick, untrack } from 'svelte';
  import Switch from '../../lib/design/Switch.svelte';
  import type { BodyHost } from '../../lib/modules/types';
  import { grow } from '../../shell/grow';
  import { NEW, queries } from './adapter';
  import { useApp } from '../../shell/store.svelte';
  import { pasted } from './links';
  import type { ApplyLine, ApplyResume } from './types';
  import { markOf, jobName } from './words';

  let {
    resumes,
    tailoring,
    host,
  }: { resumes: ApplyResume[]; tailoring: boolean; host: BodyHost } = $props();

  const key = (name: string) => `apply:${NEW}:${name}`;
  const value = $derived(host.draft(key('links')) ?? '');
  const review = $derived(!!host.draft(key('review')));
  const tailor = $derived(!!host.draft(key('tailor')));
  const chosen = $derived(host.draft(key('resume')) ?? '');
  const startNow = $derived(host.draft(key('when')) === 'now');
  const app = useApp();
  // Resume says what keeps it from writing, such as AI being off for it. Modules share no code, so
  // only that one word of what it read is looked at.
  const blocked = $derived(
    (app.data.resume as { overview?: { missing?: string | null } | null } | undefined)?.overview
      ?.missing,
  );
  $effect(() => {
    if (blocked && host.draft(key('tailor'))) host.setDraft(key('tailor'), undefined);
  });
  const invalid = $derived(host.problem?.field === 'apply-links' || undefined);

  /** How long the box rests before its lines are asked about. */
  const REST = 300;
  let lines = $state.raw<ApplyLine[]>([]);
  let asked = 0;
  $effect(() => {
    const text = value;
    const turn = ++asked;
    const timer = setTimeout(async () => {
      if (!text.trim()) return (lines = []);
      try {
        const module = untrack(() => host.module());
        const got = await queries.check(module.query, text);
        // Typed on since: an older answer says nothing about what is there now.
        if (turn !== asked) return;
        lines = got.lines;
        host.setDraft(key('fresh'), String(got.lines.filter((l) => l.kind === 'new').length));
      } catch {
        if (turn === asked) lines = [];
      }
    }, REST);
    return () => clearTimeout(timer);
  });

  function typed(text: string) {
    host.setDraft(key('links'), text || undefined);
    // What was counted is for other words.
    host.setDraft(key('fresh'), undefined);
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

  const MARK = { new: 'New', here: 'Already here', twice: 'Already here', not_a_link: 'Not a link' };
  const short = (text: string) => text.replace(/^https?:\/\/(www\.)?/, '');
</script>

<div>
  <label class="label" for="apply-links">Links</label>
  <textarea
    class="field links"
    id="apply-links"
    rows="5"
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
{#if lines.length}
  <ul class="parsed" aria-label="What was pasted" aria-live="polite">
    {#each lines as line, i (i)}
      {@const job = line.job}
      <li>
        <span class="pmark {line.kind}">{MARK[line.kind]}</span>
        <span class="purl">
          <span>{short(line.text)}</span>
          {#if line.kind === 'here' && job}
            <button type="button" class="link" onclick={() => host.run({ label: 'Open', open: { module: 'apply', id: job.id } })}>Same as {jobName(job)}, {markOf(job).label.toLowerCase()}</button>
          {:else if line.kind === 'twice'}
            <span class="sub">Pasted twice. It is added once.</span>
          {/if}
        </span>
      </li>
    {/each}
  </ul>
{/if}
<fieldset class="whens">
  <legend class="label">Then</legend>
  <label class="when1">
    <input type="radio" name="apply-when" checked={!startNow} onchange={() => host.setDraft(key('when'), undefined)} />
    <span><b>Wait in Ready</b><small>Nothing is opened until you start it.</small></span>
  </label>
  <label class="when1">
    <input type="radio" name="apply-when" checked={startNow} onchange={() => host.setDraft(key('when'), 'now')} />
    <span><b>Start now</b><small>They join the queue straight away.</small></span>
  </label>
</fieldset>
{#snippet choice(name: string, label: string, help: string, on: boolean)}
  <!-- Pressing anywhere on the row presses the switch. -->
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="set" onclick={(e) => { if (!(e.target as Element).closest('button')) host.setDraft(key(name), on ? undefined : 'yes'); }}>
    <div class="l">
      <b>{label}</b>
      <small>{help}</small>
    </div>
    <Switch {label} checked={on} onchange={(next) => host.setDraft(key(name), next ? 'yes' : undefined)} />
  </div>
{/snippet}
{@render choice('review', 'Review before sending', 'Each form is filled, then waits for you.', review)}
{#if tailoring && !chosen && blocked}
  <p class="sub">No tailoring: {blocked}</p>
{:else if tailoring && !chosen}
  {@render choice('tailor', 'Tailor the resume', 'Resume writes one for each posting.', tailor)}
{/if}
{#if resumes.length}
  <div class="set">
    <label class="l" for="apply-resume"><b>Resume</b></label>
    <select class="field" id="apply-resume" value={chosen} onchange={(e) => host.setDraft(key('resume'), e.currentTarget.value || undefined)}>
      <option value="">{tailoring ? 'From Resume' : 'Best match first'}</option>
      {#each resumes as r (r.id)}<option value={r.id}>{r.name}</option>{/each}
    </select>
  </div>
{/if}
