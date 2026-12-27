<!--
  One highlight as it was understood: before, what was done, with what, the result. A blank shows
  as a blank. Any part is pressed to change it.
-->
<script lang="ts">
  import { tick, untrack } from 'svelte';
  import type { BodyHost } from '../../lib/modules/types';
  import { useApp } from '../../shell/store.svelte';
  import { acts, OPEN } from './adapter';
  import { changer } from './change.svelte';
  import HighlightForm, { type Part } from './HighlightForm.svelte';
  import { inSight } from './inline';
  import Rich from './Rich.svelte';
  import type { ResumeHighlight } from './types';

  let { highlight: h, host }: { highlight: ResumeHighlight; host: BodyHost } = $props();
  const change = changer(useApp());

  const draftKey = $derived(`resume:highlight:${h.id}`);
  const answerKey = $derived(`resume:answer:${h.id}`);
  const estimateKey = $derived(`resume:estimate:${h.id}`);
  const answer = $derived(host.draft(answerKey) ?? '');
  const changing = $derived(host.draft(estimateKey));
  let part = $state<Part>('title');
  const editing = $derived(host.draft(OPEN) === `highlight:${h.id}`);
  const estimating = $derived(host.draft(OPEN) === `estimate:${h.id}`);
  let card = $state<HTMLElement>();

  function edit(from: Part) {
    part = from;
    host.setDraft(OPEN, `highlight:${h.id}`);
  }
  // However the form closes, the focus goes back to the part it was opened from.
  let was = false;
  $effect(() => {
    const open = editing;
    // Not where another form has been opened, which takes the focus itself.
    if (was && !open && host.draft(OPEN) === undefined)
      untrack(async () => {
        await tick();
        card?.querySelector<HTMLElement>(`[data-edit="${part}"]`)?.focus();
      });
    was = open;
  });
  async function estimate(open: boolean) {
    host.setDraft(OPEN, open ? `estimate:${h.id}` : undefined);
    await tick();
    card?.querySelector<HTMLElement>(open ? '[data-estimate]' : '[data-change]')?.focus();
  }
  const done = () => host.setDraft(OPEN, undefined);

  const MARKS = { new: 'New', changed: 'Changed', suggested: 'Suggested', outdated: 'Out of date', none: '' };
  const rows = $derived<{ part: Part; label: string; text: string; blank: string }[]>([
    { part: 'before', label: 'Before', text: h.before, blank: 'Not said' },
    { part: 'did', label: 'You did', text: h.did, blank: 'Not said' },
    { part: 'with', label: 'With', text: h.with.join(', '), blank: 'Not said' },
    { part: 'result', label: 'Result', text: h.result, blank: 'Not said yet' },
  ]);

  async function tell(event?: SubmitEvent) {
    event?.preventDefault();
    const text = answer.trim();
    if (!text) return;
    const input = { text, entry: h.entry, highlight: h.id, gap: null, repo: null, file: null };
    if (await change.run(acts.tell(input))) host.setDraft(answerKey, undefined);
  }
  /** Once an estimate is decided: the question's field, else the highlight's name. */
  const onward = () =>
    (document.documentElement.dataset.touched
      ? null
      : card?.querySelector<HTMLElement>('.r-answer input:not([data-estimate])')) ??
    card?.querySelector<HTMLElement>('[data-edit="title"]');
  /** The estimate that was the user's own has nothing it was worked out from. */
  const own = $derived(h.estimate?.working === 'Your own number');
  async function accept(event?: SubmitEvent) {
    event?.preventDefault();
    const text = (changing ?? h.estimate?.text ?? '').trim();
    if (text && (await change.run(acts.estimateAccept(h.id, text), onward))) {
      host.setDraft(estimateKey, undefined);
      if (estimating) done();
    }
  }
  /** ⌘↵ sends what is in this field, not what the dialog's main button would. */
  function send(event: KeyboardEvent, run: () => void) {
    if (event.key !== 'Enter' || !(event.metaKey || event.ctrlKey)) return;
    event.preventDefault();
    run();
  }
</script>

<article class="r-hl" class:suggested={h.mark === 'suggested'} aria-label={h.title} bind:this={card}>
  {#if editing}
    <HighlightForm entry={h.entry} highlight={h} focus={part} {draftKey} {host} {done} />
  {:else}
    <header>
      <h4>
        <button type="button" class="r-part r-name" data-edit="title" aria-label="Edit name: {h.title}" disabled={host.off} onclick={() => edit('title')}>{h.title}</button>
      </h4>
      {#if h.mark !== 'none'}<span class="r-tag" class:warn={h.mark === 'outdated'}>{MARKS[h.mark]}</span>{/if}
    </header>
    <dl class="r-parts">
      {#each rows as row (row.part)}
        <div>
          <dt>{row.label}</dt>
          <dd>
            <button type="button" class="r-part" class:blank={!row.text} data-edit={row.part} aria-label="Edit {row.label}: {row.text || row.blank}" disabled={host.off} onclick={() => edit(row.part)}>{row.text || row.blank}</button>
          </dd>
        </div>
      {/each}
      {#if h.details.length}
        <div>
          <dt>Also</dt>
          <dd>
            <button type="button" class="r-part" data-edit="details" aria-label="Edit details: {h.details.join('. ')}" disabled={host.off} onclick={() => edit('details')}>
              {#each h.details as detail, i (i)}<span class="r-line">{detail}</span>{/each}
            </button>
          </dd>
        </div>
      {/if}
    </dl>

    {#if h.mark === 'suggested'}
      <div class="r-ask">
        <p class="sub">From the repository. It is not used until you keep it.</p>
        <div class="actions">
          <button type="button" class="btn" aria-label="Keep {h.title}" disabled={change.off} onclick={() => change.run(acts.keep([h.id]))}>Keep</button>
          <button type="button" class="btn plain" aria-label="Drop {h.title}" disabled={change.off} onclick={() => change.run(acts.drop([h.id]))}>Drop</button>
        </div>
      </div>
    {:else if h.mark === 'outdated' && h.suggestion}
      <div class="r-ask">
        <p>The repository now says: <b>{h.suggestion}</b></p>
        <div class="actions">
          <button type="button" class="btn" aria-label="Keep the new wording of {h.title}" disabled={change.off} onclick={() => change.run(acts.keep([h.id]))}>Change it</button>
          <button type="button" class="btn plain" aria-label="Leave {h.title} as it is" disabled={change.off} onclick={() => change.run(acts.drop([h.id]))}>Leave it</button>
        </div>
      </div>
    {/if}

    {#if h.question && h.mark !== 'suggested'}
      <form class="r-ask r-inline" onsubmit={tell} {@attach inSight}>
        <label for={answerKey}>{h.question}</label>
        <div class="r-answer">
          <input class="field" id={answerKey} autocomplete="off" enterkeyhint="send" placeholder="Your answer" value={answer} oninput={(e) => host.setDraft(answerKey, e.currentTarget.value || undefined)} onkeydown={(e) => send(e, () => void tell())} />
          <button type="submit" class="btn" disabled={change.off || !answer.trim()}>Add</button>
          <button type="button" class="btn plain" aria-label="Skip this question" disabled={change.off} onclick={() => change.run(acts.skip(h.id))}>Skip</button>
        </div>
      </form>
    {/if}

    {#if h.estimate && !h.estimate.accepted && h.mark !== 'suggested'}
      <div class="r-ask r-inline" {@attach inSight}>
        {#if !estimating}
          <p>Estimate: <b>{h.estimate.text}</b></p>
        {/if}
        <p class="sub">{own ? 'Your own number' : `Worked out from ${h.estimate.working}`}. Not used until you say so.</p>
        {#if !estimating}
          <div class="actions">
            <button type="button" class="btn" disabled={change.off} onclick={() => accept()}>Use this</button>
            <button type="button" class="btn plain" disabled={change.off} data-change onclick={() => estimate(true)}>Change</button>
            <button type="button" class="btn plain" aria-label="No, do not use this estimate" disabled={change.off} onclick={() => change.run(acts.estimateDrop(h.id), onward)}>No</button>
          </div>
        {:else}
          <form class="r-answer" onsubmit={accept}>
            <input class="field" autocomplete="off" aria-label="Your estimate" data-estimate value={changing ?? h.estimate.text} oninput={(e) => host.setDraft(estimateKey, e.currentTarget.value)} onkeydown={(e) => send(e, () => void accept())} />
            <button type="submit" class="btn" disabled={change.off || !(changing ?? h.estimate.text).trim()}>Use this</button>
            <button type="button" class="btn plain" onclick={() => { host.setDraft(estimateKey, undefined); void estimate(false); }}>Cancel</button>
          </form>
        {/if}
      </div>
    {:else if h.estimate?.accepted}
      <p class="sub">{own ? `Your own number: ${h.estimate.text}` : `Estimate you accepted: ${h.estimate.text} (from ${h.estimate.working})`}</p>
    {/if}

    {#if h.readsAs}
      <p class="r-reads"><span class="label">Reads as</span><Rich text={h.readsAs} /></p>
    {/if}
    {#if change.refused}<p class="err" role="alert">{change.refused}</p>{/if}
  {/if}
</article>
