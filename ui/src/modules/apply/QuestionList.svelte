<!-- Open questions, one after another. Return moves to the next. -->
<script lang="ts">
  import type { BodyHost } from '../../lib/modules/types';
  import Question from './Question.svelte';
  import type { ApplyQuestion } from './types';

  let { questions, host, waiting = true }: { questions: ApplyQuestion[]; host: BodyHost; waiting?: boolean } =
    $props();

  let list = $state<HTMLElement>();
  function next(from: number) {
    const after = [...(list?.querySelectorAll('[data-question]') ?? [])][from + 1];
    const field = after?.querySelector<HTMLElement>('textarea, [data-answer][tabindex="0"], [data-answer]');
    if (field) field.focus();
    else document.querySelector<HTMLElement>('#modal .mf [data-main]')?.focus();
  }
</script>

<div class="questions" bind:this={list}>
  {#each questions as q, i (q.id)}
    <Question question={q} {host} {waiting} first={i === 0} next={() => next(i)} />
  {/each}
</div>
