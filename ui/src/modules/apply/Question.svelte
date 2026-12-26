<!-- One open question: who waits for it, the answer, and where the answer is kept. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import { arrowStep } from '../../lib/design/radio';
  import type { BodyHost } from '../../lib/modules/types';
  import { grow } from '../../shell/grow';
  import { answerOf, chosen, fieldId, joined, scopeKey, scopeOf, valueKey } from './answering';
  import type { ApplyQuestion } from './types';
  import { jobName, listNames } from './words';

  let {
    question: q,
    host,
    first = false,
    next,
    waiting = true,
  }: {
    question: ApplyQuestion;
    host: BodyHost;
    first?: boolean;
    /** Move to the next question's answer. */
    next: () => void;
    /** Say which jobs wait for it. */
    waiting?: boolean;
  } = $props();

  /** More options than this are picked from a list. */
  const CHIPS = 6;

  const read = (key: string) => host.draft(key);
  const value = $derived(answerOf(q, read));
  const scope = $derived(scopeOf(q, read));
  const id = $derived(fieldId(q.id));
  // "This company" says nothing when jobs at several companies wait for the one answer.
  const oneCompany = $derived(
    scope === 'company' || new Set(q.jobs.map((j) => j.company || j.site)).size < 2,
  );
  const selected = $derived(q.many ? chosen(value) : [value]);
  const set = (v: string) => {
    host.setDraft(valueKey(q.id), v);
    host.clearProblem();
  };
  const toggle = (option: string) =>
    set(joined(q.options.filter((o) => (o === option) !== selected.includes(o))));
  const replaces = $derived(q.now !== null && !!value.trim() && value.trim() !== q.now && scope !== 'job');

  function returned(e: KeyboardEvent) {
    if (e.key !== 'Enter' || e.shiftKey || e.metaKey || e.ctrlKey || e.isComposing) return;
    e.preventDefault();
    next();
  }
</script>

<div class="question" data-question>
  {#if q.options.length === 0}
    <label class="ask" for={id}>{q.question}</label>
  {:else}
    <span class="ask" id="{id}-label">{q.question}</span>
  {/if}
  {#if waiting}<p class="sub">For {listNames(q.jobs.map(jobName))}</p>{/if}

  {#if q.options.length === 0}
    <textarea class="field answer" {id} rows="1" data-first={first || undefined} {value} use:grow={value} oninput={(e) => set(e.currentTarget.value)} onkeydown={returned}></textarea>
  {:else if q.many}
    <div class="chips" {id} role="group" aria-labelledby="{id}-label">
      {#each q.options as option (option)}
        <button type="button" class="chip" aria-pressed={selected.includes(option)} data-first={(first && option === q.options[0]) || undefined} data-answer onclick={() => toggle(option)}>
          {#if selected.includes(option)}<Icon name="check" />{/if}{option}
        </button>
      {/each}
    </div>
  {:else if q.options.length <= CHIPS}
    <div class="chips" {id} role="radiogroup" aria-labelledby="{id}-label">
      {#each q.options as option, i (option)}
        {@const on = value === option}
        <button type="button" class="chip" role="radio" aria-checked={on} tabindex={on || (!q.options.includes(value) && i === 0) ? 0 : -1} data-first={(first && i === 0) || undefined} data-answer onclick={() => set(option)} onkeydown={(e) => arrowStep(e, i, q.options.length, (n) => set(q.options[n]!))}>
          {#if on}<Icon name="check" />{/if}{option}
        </button>
      {/each}
    </div>
  {:else}
    <select class="field" {id} aria-labelledby="{id}-label" data-first={first || undefined} data-answer {value} onchange={(e) => set(e.currentTarget.value)}>
      <option value="">Choose</option>
      {#each q.options as option (option)}<option value={option}>{option}</option>{/each}
    </select>
  {/if}

  {#if replaces}<p class="sub">Replaces {q.now} with {value.trim()}.</p>{/if}
  <label class="kept sub">
    Saved to
    <select aria-label="Keep the answer to {q.question}" value={scope} onchange={(e) => host.setDraft(scopeKey(q.id), e.currentTarget.value)}>
      <option value="profile">Your profile</option>
      {#if oneCompany}<option value="company">This company</option>{/if}
      <option value="job">This job only</option>
    </select>
  </label>
</div>
